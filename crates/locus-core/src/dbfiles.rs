//! Public sequence databases fetched from their official sites into a folder
//! of the user, only when the user asks. Nothing is bundled with GBX.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

/// The files GBX can fetch itself: id, file name on disk, official address.
/// Only fixed addresses of the official sites: never an address from outside.
const SOURCES: &[(&str, &str, &str)] = &[
    ("swissprot", "uniprot_sprot.fasta.gz", "https://ftp.uniprot.org/pub/databases/uniprot/current_release/knowledgebase/complete/uniprot_sprot.fasta.gz"),
    ("tcdb", "tcdb.fasta", "https://www.tcdb.org/public/tcdb"),
    ("merops", "merops_scan.lib", "https://ftp.ebi.ac.uk/pub/databases/merops/current_release/merops_scan.lib"),
];

#[derive(Default)]
pub struct Job {
    pub received: AtomicU64,
    pub total: AtomicU64,
    pub stop: AtomicBool,
    pub running: AtomicBool,
    pub error: Mutex<String>,
}

#[derive(Default)]
pub struct Downloads {
    jobs: Mutex<HashMap<String, Arc<Job>>>,
}

/// Where the databases are kept: Documents/GBX/databases in the home of the user.
pub fn folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let docs = home.join("Documents");
    (if docs.is_dir() { docs } else { home }).join("GBX").join("databases")
}

fn source(id: &str) -> Result<(&'static str, &'static str), String> {
    SOURCES.iter().find(|s| s.0 == id).map(|s| (s.1, s.2)).ok_or_else(|| format!("'{}' is not a database GBX can download", id))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().try_proxy_from_env(true).timeout_connect(std::time::Duration::from_secs(20)).timeout_read(std::time::Duration::from_secs(60)).user_agent(concat!("GBX/", env!("CARGO_PKG_VERSION"), " (genome browser; https://github.com/CMU-unipr/GBX)")).build()
}

fn explain(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, _) => format!("the site answered with error {}", code),
        ureq::Error::Transport(t) => format!("the site cannot be reached ({}). Check the internet connection", t),
    }
}

/// Size and date of the file on the official site, without downloading it.
pub fn remote(id: &str) -> Result<Value, String> {
    let (_, url) = source(id)?;
    let r = agent().head(url).call().map_err(explain)?;
    Ok(json!({ "id": id, "url": url, "bytes": r.header("Content-Length").and_then(|v| v.parse::<u64>().ok()), "modified": r.header("Last-Modified") }))
}

/// The files already in the folder and the state of each download.
pub fn list(d: &Downloads) -> Value {
    let dir = folder();
    let jobs = d.jobs.lock().unwrap();
    let files: Vec<Value> = SOURCES
        .iter()
        .map(|(id, name, url)| {
            let path = dir.join(name);
            let meta = std::fs::metadata(&path).ok();
            let info: Value = std::fs::read_to_string(dir.join(format!("{}.json", name))).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
            let job = jobs.get(*id);
            json!({
                "id": id, "url": url, "path": path.to_string_lossy(), "present": meta.is_some(), "bytes": meta.as_ref().map(|m| m.len()),
                "downloaded": info.get("downloaded"), "modified": info.get("modified"),
                "running": job.is_some_and(|j| j.running.load(Ordering::SeqCst)),
                "received": job.map(|j| j.received.load(Ordering::SeqCst)), "total": job.map(|j| j.total.load(Ordering::SeqCst)),
                "error": job.map(|j| j.error.lock().unwrap().clone()).filter(|e| !e.is_empty()),
            })
        })
        .collect();
    json!({ "folder": dir.to_string_lossy(), "files": files })
}

pub fn stop(d: &Downloads, id: &str) {
    if let Some(j) = d.jobs.lock().unwrap().get(id) {
        j.stop.store(true, Ordering::SeqCst);
    }
}

/// Start the download in the background; `list` reports how far it is.
pub fn start(d: &Downloads, id: &str) -> Result<Value, String> {
    let (name, url) = source(id)?;
    let job = {
        let mut jobs = d.jobs.lock().unwrap();
        if jobs.get(id).is_some_and(|j| j.running.load(Ordering::SeqCst)) {
            return Err("this download is already running".into());
        }
        let j = Arc::new(Job::default());
        j.running.store(true, Ordering::SeqCst);
        jobs.insert(id.to_string(), Arc::clone(&j));
        j
    };
    let dir = folder();
    std::thread::spawn(move || {
        let result = fetch(&job, &dir, name, url);
        if let Err(e) = result {
            let _ = std::fs::remove_file(dir.join(format!("{}.part", name)));
            *job.error.lock().unwrap() = e;
        }
        job.running.store(false, Ordering::SeqCst);
    });
    Ok(json!({ "started": true }))
}

fn fetch(job: &Job, dir: &std::path::Path, name: &str, url: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the folder {}: {}", dir.display(), e))?;
    let r = agent().get(url).call().map_err(explain)?;
    job.total.store(r.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0), Ordering::SeqCst);
    let modified = r.header("Last-Modified").map(str::to_string);
    let part = dir.join(format!("{}.part", name));
    let mut out = std::fs::File::create(&part).map_err(|e| format!("cannot write in {}: {}", dir.display(), e))?;
    let mut reader = r.into_reader();
    let mut buf = vec![0u8; 1 << 16];
    let mut first = true;
    loop {
        if job.stop.load(Ordering::SeqCst) {
            return Err("stopped".into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("the download broke off ({}). Try again", e))?;
        if n == 0 {
            break;
        }
        if first {
            // a sequence file starts with '>' or is gzip; anything else is a web page of the site
            first = false;
            if !(buf[0] == b'>' || (n > 1 && buf[0] == 0x1f && buf[1] == 0x8b)) {
                return Err("the site did not send the sequence file (it sent a web page). Download it from the official site and add it with \"Add a file\"".into());
            }
        }
        out.write_all(&buf[..n]).map_err(|e| format!("cannot write the file: {}", e))?;
        job.received.fetch_add(n as u64, Ordering::SeqCst);
    }
    let (got, want) = (job.received.load(Ordering::SeqCst), job.total.load(Ordering::SeqCst));
    if got == 0 || (want > 0 && got != want) {
        return Err("the download is incomplete. Try again".into());
    }
    drop(out);
    let dest = dir.join(name);
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(&part, &dest).map_err(|e| format!("cannot save the file: {}", e))?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = std::fs::write(dir.join(format!("{}.json", name)), json!({ "url": url, "modified": modified, "downloaded": secs, "bytes": got }).to_string());
    Ok(())
}

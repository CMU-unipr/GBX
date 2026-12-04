//! Count reads per gene like the app does, and write the SAF annotation used,
//! so the result can be compared with featureCounts:
//!
//!   cargo run --release --example count_bam -- GENOME OUT_PREFIX BAM...
//!
//! Writes OUT_PREFIX.saf and OUT_PREFIX.{unstranded,forward,reverse}.tsv
use std::time::{Duration, Instant};

use serde_json::{json, Value};

fn main() {
    let mut args = std::env::args().skip(1);
    let genome = args.next().expect("genome");
    let prefix = args.next().expect("out prefix");
    let bams: Vec<String> = args.collect();
    let st = locus_core::State::new();
    let info = st.open_path(&genome).expect("open genome");
    let gid = info.id;
    st.dispatch("export_saf", json!({"genomeId": gid, "path": format!("{prefix}.saf")})).unwrap();
    let t = Instant::now();
    let mut ids = Vec::new();
    for b in &bams {
        let s = st.dispatch("add_bam", json!({"genomeId": gid, "path": b})).expect("add bam");
        ids.push(s["id"].as_u64().unwrap());
    }
    loop {
        let list = st.dispatch("list_samples", json!({"genomeId": gid})).unwrap();
        let list = list.as_array().unwrap();
        if let Some(f) = list.iter().find(|s| s["status"] == "failed") {
            panic!("scan failed: {}", f["error"]);
        }
        if list.iter().all(|s| s["status"] == "done") {
            for s in list {
                let r = &s["result"];
                eprintln!(
                    "{}: {} fragments, paired={}, sense fraction {:.3} -> {}",
                    s["name"], r["fragments"], r["paired"], r["senseFraction"].as_f64().unwrap(), r["inferredLibrary"]
                );
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!("scanned {} BAM in {:.2?}", bams.len(), t.elapsed());
    for lib in ["unstranded", "forward", "reverse"] {
        let c: Value = st.dispatch("get_counts", json!({"genomeId": gid, "library": lib})).unwrap();
        let feats = c["features"].as_array().unwrap();
        let cols = c["counts"].as_array().unwrap();
        let mut out = String::from("label");
        for s in c["samples"].as_array().unwrap() {
            out.push('\t');
            out.push_str(s["name"].as_str().unwrap());
        }
        out.push('\n');
        for (i, f) in feats.iter().enumerate() {
            out.push_str(f["label"].as_str().unwrap());
            for col in cols {
                out.push('\t');
                out.push_str(&col[i].to_string());
            }
            out.push('\n');
        }
        std::fs::write(format!("{prefix}.{lib}.tsv"), out).unwrap();
    }
}

//! Development server for Locus.
//!
//! Serves the built interface (`ui/dist`) and the same command API as the
//! desktop app over HTTP, so the interface can be developed and tested in a
//! normal browser:
//!
//!   cargo run -p locus-dev -- [--port 7878] [--dist ui/dist] [FILE...] [--bam BAM]...
//!
//! `POST /api/<command>` with a JSON body runs a command.
//! `POST /api/open_bytes?name=<file name>` with the raw file as body opens it.
//! Listens on 127.0.0.1 only.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use locus_core::State;
use tiny_http::{Header, Method, Response, Server};

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn main() {
    let mut port = 7878u16;
    let mut dist = PathBuf::from("ui/dist");
    let mut files = Vec::new();
    let mut bams = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port),
            "--dist" => dist = PathBuf::from(args.next().unwrap_or_default()),
            "--bam" => bams.extend(args.next()),
            _ => files.push(a),
        }
    }
    let state = Arc::new(State::new());
    let mut last = None;
    for f in &files {
        match state.open_path(f) {
            Ok(info) => {
                eprintln!("opened {} as genome {}", f, info.id);
                last = Some(info.id);
            }
            Err(e) => eprintln!("cannot open {}: {}", f, e),
        }
    }
    if let Some(gid) = last {
        for b in &bams {
            match state.dispatch("add_bam", serde_json::json!({"genomeId": gid, "path": b})) {
                Ok(_) => eprintln!("added {}", b),
                Err(e) => eprintln!("cannot add {}: {}", b, e),
            }
        }
    }
    let server = Server::http(("127.0.0.1", port)).expect("cannot bind port");
    eprintln!("GBX dev server on http://127.0.0.1:{}", port);

    for mut req in server.incoming_requests() {
        let state = Arc::clone(&state);
        let dist = dist.clone();
        std::thread::spawn(move || {
        let url = req.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let path = path.to_string();
        if let Some(cmd) = path.strip_prefix("/api/") {
            if *req.method() != Method::Post {
                let _ = req.respond(Response::from_string("use POST").with_status_code(405));
                return;
            }
            let mut body = Vec::new();
            if req.as_reader().read_to_end(&mut body).is_err() {
                let _ = req.respond(Response::from_string("bad body").with_status_code(400));
                return;
            }
            let result = if cmd == "example_dir" {
                let d = std::env::var("GBX_EXAMPLE_DIR").unwrap_or_else(|_| "testdata/example".into());
                std::fs::canonicalize(&d)
                    .map(|p| serde_json::Value::String(p.to_string_lossy().into_owned()))
                    .map_err(|e| format!("example data not found in '{}': {}", d, e))
            } else if cmd == "open_bytes" {
                let name = query
                    .split('&')
                    .find_map(|kv| kv.strip_prefix("name="))
                    .map(percent_decode)
                    .unwrap_or_else(|| "upload".into());
                state
                    .open_bytes(&name, body)
                    .and_then(|i| serde_json::to_value(i).map_err(|e| e.to_string()))
            } else {
                let args: serde_json::Value = if body.is_empty() {
                    serde_json::Value::Null
                } else {
                    match serde_json::from_slice(&body) {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = req.respond(
                                Response::from_string(format!("invalid JSON: {}", e))
                                    .with_status_code(400),
                            );
                            return;
                        }
                    }
                };
                state.dispatch(cmd, args)
            };
            let resp = match result {
                Ok(v) => Response::from_string(v.to_string())
                    .with_header(header("Content-Type", "application/json")),
                Err(e) => Response::from_string(e).with_status_code(422),
            };
            let _ = req.respond(resp);
            return;
        }
        // static files
        let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
        if rel.contains("..") {
            let _ = req.respond(Response::from_string("forbidden").with_status_code(403));
            return;
        }
        let file = dist.join(rel);
        let file = if file.is_file() { file } else { dist.join("index.html") };
        match std::fs::read(&file) {
            Ok(bytes) => {
                let _ = req.respond(
                    Response::from_data(bytes).with_header(header("Content-Type", content_type(&file))),
                );
            }
            Err(_) => {
                let _ = req.respond(
                    Response::from_string("interface not built: run `npm run build` in ui/")
                        .with_status_code(404),
                );
            }
        }
        });
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| (c as char).to_digit(16);
                if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

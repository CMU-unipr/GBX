//! Desktop shell of GBX: exposes the engine to the interface through a single
//! `api_call` command and opens files passed on the command line or by the
//! operating system (double click / "Open with").

use std::path::Path;
use std::sync::Arc;

use locus_core::State;
#[cfg(target_os = "macos")]
use tauri::{Emitter, Manager};

type Engine = Arc<State>;

/// Folder with the bundled example data (genome + RNA-seq BAM files).
#[tauri::command]
fn example_dir(app: tauri::AppHandle) -> Result<String, String> {
    use tauri::Manager;
    let p = app
        .path()
        .resolve("example", tauri::path::BaseDirectory::Resource)
        .map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().into_owned())
}

/// Run an engine command off the main thread.
#[tauri::command]
async fn api_call(
    engine: tauri::State<'_, Engine>,
    cmd: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || engine.dispatch(&cmd, args))
        .await
        .map_err(|e| e.to_string())?
}

pub fn run() {
    let engine: Engine = Arc::new(State::new());

    // Files given on the command line (Windows / Linux file associations).
    for arg in std::env::args().skip(1) {
        if !arg.starts_with('-') && Path::new(&arg).is_file() {
            if let Err(e) = engine.open_path(&arg) {
                eprintln!("cannot open {}: {}", arg, e);
            }
        }
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(engine)
        .invoke_handler(tauri::generate_handler![api_call, example_dir])
        .build(tauri::generate_context!())
        .expect("error while building GBX");

    app.run(|_handle, _event| {
        // macOS delivers files opened from Finder as an event.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &_event {
            let engine = _handle.state::<Engine>().inner().clone();
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    match engine.open_path(&path.to_string_lossy()) {
                        Ok(info) => {
                            let _ = _handle.emit("genome-opened", info);
                        }
                        Err(e) => eprintln!("cannot open {}: {}", path.display(), e),
                    }
                }
            }
        }
    });
}

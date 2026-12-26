// No console window beside the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use klab_engine::api::App;
use serde_json::Value;
use std::sync::Arc;
use tauri::{Manager, State};

/// Off the window's thread: ending a program waits for its last step.
#[tauri::command]
async fn engine(app: State<'_, Arc<App>>, op: String, args: Value) -> Result<Value, String> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || app.call(&op, args)).await.map_err(|e| e.to_string())?
}

fn klab(path: &str) -> Result<&std::path::Path, String> {
    let p = std::path::Path::new(path);
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("klab")) { Ok(p) } else { Err("kLab programs end in .klab.".into()) }
}

#[tauri::command]
async fn read_program(path: String) -> Result<String, String> {
    std::fs::read_to_string(klab(&path)?).map_err(|e| format!("Could not open {path}: {e}"))
}

/// Written beside it first, so that a failure cannot spoil the old file.
#[tauri::command]
async fn write_program(path: String, text: String) -> Result<(), String> {
    let p = klab(&path)?;
    let new = p.with_extension("klab-new");
    std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, p)).map_err(|e| format!("Could not save {path}: {e}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(App::default()))
        .invoke_handler(tauri::generate_handler![engine, read_program, write_program])
        .on_window_event(|w, e| {
            // Lets go of the serial ports in good order.
            if let tauri::WindowEvent::Destroyed = e {
                let _ = w.state::<Arc<App>>().call("abort", Value::Null);
            }
        })
        .run(tauri::generate_context!())
        .expect("kLab could not start");
}

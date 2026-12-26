// No console window beside the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod picture;
mod tools;

use labcraft_engine::api::App;
use serde_json::Value;
use std::sync::Arc;
use tauri_plugin_dialog::DialogExt;
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewWindow, WindowEvent, Wry};

/// Off the window's thread: ending a program waits for its last step.
#[tauri::command]
async fn engine(app: State<'_, Arc<App>>, op: String, args: Value) -> Result<Value, String> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || app.call(&op, args)).await.map_err(|e| e.to_string())?
}

/// Until version 38 the program was called kLab, and until version 44 VIcraft;
/// their files still open.
fn labcraft(path: &str) -> Result<&std::path::Path, String> {
    let p = std::path::Path::new(path);
    if p.extension().is_some_and(|e| ["labcraft", "vicraft", "klab"].iter().any(|k| e.eq_ignore_ascii_case(k))) { Ok(p) } else { Err("LabCraft programs end in .labcraft.".into()) }
}

#[tauri::command]
async fn read_program(path: String) -> Result<String, String> {
    std::fs::read_to_string(labcraft(&path)?).map_err(|e| format!("Could not open {path}: {e}"))
}

/// Written beside it first, so that a failure cannot spoil the old file.
#[tauri::command]
async fn write_program(path: String, text: String, fresh: Option<bool>) -> Result<(), String> {
    let p = labcraft(&path)?;
    if fresh == Some(true) && p.exists() {
        return Err(format!("There is a file {path} already. Ask the user whether it may be replaced, then give replace: true."));
    }
    let new = p.with_extension("labcraft-new");
    std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, p)).map_err(|e| format!("Could not save {path}: {e}"))
}

/// What a window shows, as a PNG in base64; none where only the page itself can tell.
#[tauri::command]
async fn picture(app: AppHandle, window: String) -> Result<Option<String>, String> {
    let w = app.get_webview_window(&window).ok_or("no such window")?;
    tauri::async_runtime::spawn_blocking(move || picture::take(&w)).await.map_err(|e| e.to_string())?
}

fn seen(app: &AppHandle, label: &str) -> bool {
    app.get_webview_window(label).is_some_and(|w| w.is_visible().unwrap_or(false))
}
/// The start-up image has done its work; Getting Started too, once a program is open.
fn put_away(app: &AppHandle, labels: &[&str]) {
    for w in labels.iter().filter_map(|l| app.get_webview_window(l)) {
        let _ = if w.label() == "splash" { w.destroy() } else { w.hide() };
    }
}
fn show_start(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("start") {
        w.show()?;
        w.unminimize()?;
        w.set_focus()?;
    }
    put_away(app, &["splash"]);
    Ok(())
}
fn end(app: &AppHandle, engine: &App) {
    // Lets go of the serial ports in good order.
    let _ = engine.call("abort", Value::Null);
    app.exit(0);
}

/// Front panel at the left, block diagram beside it, each only as large as what
/// is in it. They stay where the panel is; the first time, in the middle.
fn arrange(app: &AppHandle, panel_size: (f64, f64), main_size: (f64, f64)) -> tauri::Result<()> {
    const GAP: f64 = 8.0;
    let (Some(panel), Some(main)) = (app.get_webview_window("panel"), app.get_webview_window("main")) else { return Ok(()) };
    // A window that fills the screen was made so by hand.
    if main.is_fullscreen()? || panel.is_fullscreen()? {
        return Ok(());
    }
    let fresh = !panel.is_visible()?;
    let Some(m) = (if fresh { &main } else { &panel }).current_monitor()?.or(app.primary_monitor()?) else { return Ok(()) };
    let area = m.work_area();
    let (at, size): (LogicalPosition<f64>, LogicalSize<f64>) = (area.position.to_logical(m.scale_factor()), area.size.to_logical(m.scale_factor()));
    // Where both sizes are told the same, as on a Mac, a size set has the title
    // bar in it, and the page gets that much less.
    let bar = main.outer_size()?.height.saturating_sub(main.inner_size()?.height) as f64 / m.scale_factor();
    let (bar, more) = if bar > 0.0 { (bar, 0.0) } else { (28.0, 28.0) };
    // Never the whole screen: nine tenths of it at most.
    let (most_w, most_h) = (size.width * 0.9, size.height * 0.9 - bar);
    let fit = |(w, h): (f64, f64)| (w.min(most_w), h.min(most_h));
    let ((pw, ph), (mw, mh)) = (fit(panel_size), fit(main_size));
    // Side by side; where there is no room for that, one partly over the other,
    // the diagram further to the right and lower down.
    // The diagram's palette has its place at the right of it.
    let all = mw + GAP + tools::WIDTH;
    let beside = pw + GAP + all <= most_w;
    let dx = if beside { pw + GAP } else { (most_w - all).max(0.0) };
    let dy = if beside { 0.0 } else { (most_h - mh).clamp(0.0, ph) };
    let (over, under) = (size.width - pw.max(dx + all), size.height - bar - ph.max(dy + mh));
    let (x, y) = if fresh {
        (at.x + over / 2.0, at.y + under / 3.0)
    } else {
        let now: LogicalPosition<f64> = panel.outer_position()?.to_logical(m.scale_factor());
        (now.x.min(at.x + over).max(at.x), now.y.min(at.y + under).max(at.y))
    };
    let place = |w: &WebviewWindow, x: f64, y: f64, width: f64, height: f64| {
        w.unmaximize()?;
        w.set_size(LogicalSize::new(width, height + more))?;
        w.set_position(LogicalPosition::new(x, y))?;
        w.show()
    };
    place(&panel, x, y, pw, ph)?;
    place(&main, x + dx, y + dy, mw, mh)?;
    let edge = at.x + size.width - tools::WIDTH;
    tools::beside(app, "main", (x + dx + mw + GAP).min(edge), y + dy);
    tools::beside(app, "panel", (x + pw + GAP).min(edge), y);
    put_away(app, &["splash", "start"]);
    Ok(())
}

#[tauri::command]
async fn windows(app: AppHandle, window: WebviewWindow, engine: State<'_, Arc<App>>, what: String, panel: Option<(f64, f64)>, diagram: Option<(f64, f64)>) -> Result<(), String> {
    match what.as_str() {
        "tile" => arrange(&app, panel.unwrap_or((720.0, 600.0)), diagram.unwrap_or((900.0, 600.0))).and_then(|_| window.set_focus()),
        "dark" | "light" => {
            app.set_theme(Some(if what == "dark" { tauri::Theme::Dark } else { tauri::Theme::Light }));
            Ok(())
        }
        "quit" => {
            end(&app, &engine);
            Ok(())
        }
        "start" => show_start(&app),
        // Its page asks for this once it is drawn.
        "splash" => window.show(),
        _ => {
            let other = if window.label() == "main" { "panel" } else { "main" };
            app.get_webview_window(other).map_or(Ok(()), |w| w.show().and_then(|_| w.unminimize()).and_then(|_| w.set_focus()))
        }
    }.map_err(|e| e.to_string())
}

/// Puts the Arduino sketch in Documents/LabCraft and shows its folder.
fn firmware(app: &AppHandle) -> Result<(), String> {
    let dir = app.path().document_dir().map_err(|e| e.to_string())?.join("LabCraft").join("LabCraft_Arduino");
    let sketch = include_str!("../../firmware/LabCraft_Arduino/LabCraft_Arduino.ino");
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("LabCraft_Arduino.ino"), sketch)).map_err(|e| e.to_string())?;
    let show = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(show).arg(&dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str, keys: &str| MenuItem::with_id(app, id, text, true, if keys.is_empty() { None } else { Some(keys) });
    let line = || PredefinedMenuItem::separator(app);
    let own = Submenu::with_items(app, "LabCraft", true, &[
        &PredefinedMenuItem::about(app, None, Some(AboutMetadata::default()))?, &line()?,
        &PredefinedMenuItem::hide(app, None)?, &PredefinedMenuItem::hide_others(app, None)?, &line()?, &item("quit", "Quit LabCraft", "CmdOrCtrl+Q")?,
    ])?;
    let file = Submenu::with_items(app, "File", true, &[
        &item("new", "New", "CmdOrCtrl+N")?, &item("open", "Open…", "CmdOrCtrl+O")?, &line()?, &item("save", "Save", "CmdOrCtrl+S")?, &item("save-as", "Save As…", "CmdOrCtrl+Shift+S")?, &item("save-vi", "Save a Copy as LabVIEW VI…", "")?,
    ])?;
    let edit = Submenu::with_items(app, "Edit", true, &[
        &item("undo", "Undo", "CmdOrCtrl+Z")?, &item("redo", "Redo", "CmdOrCtrl+Shift+Z")?, &line()?,
        &PredefinedMenuItem::cut(app, None)?, &PredefinedMenuItem::copy(app, None)?, &PredefinedMenuItem::paste(app, None)?, &line()?,
        &item("select-all", "Select All", "CmdOrCtrl+A")?, &item("duplicate", "Duplicate", "CmdOrCtrl+D")?, &item("broken", "Remove Broken Wires", "CmdOrCtrl+B")?, &item("clean-up", "Clean Up Diagram", "CmdOrCtrl+U")?, &line()?,
        &item("subvi", "Create Sub-VI from Selection", "")?, &item("back", "Back out of the Sub-VI", "")?,
    ])?;
    let operate = Submenu::with_items(app, "Operate", true, &[
        &item("run", "Run", "CmdOrCtrl+R")?, &item("pause", "Pause / Go On", "CmdOrCtrl+P")?, &item("step", "Step", "F10")?, &item("abort", "Stop", "CmdOrCtrl+.")?, &line()?, &item("highlight", "Highlight Execution", "")?, &line()?, &item("firmware", "Get the Arduino Sketch…", "")?,
    ])?;
    let view = Submenu::with_items(app, "View", true, &[
        &item("zoom-in", "Zoom In", "CmdOrCtrl+=")?, &item("zoom-out", "Zoom Out", "CmdOrCtrl+-")?, &item("zoom-all", "Show All of the Diagram", "CmdOrCtrl+0")?, &line()?, &item("palette", "Floating Palette", "CmdOrCtrl+K")?, &item("help", "Help Window", "Ctrl+H")?, &item("grid", "Snap to Grid", "CmdOrCtrl+G")?,
    ])?;
    let window = Submenu::with_items(app, "Window", true, &[
        &item("mcp", "Connect an AI…", "")?, &line()?, &item("switch", "Show Front Panel / Block Diagram", "CmdOrCtrl+E")?, &item("tile", "Fit Both Windows, Side by Side", "CmdOrCtrl+T")?, &line()?, &PredefinedMenuItem::minimize(app, None)?,
    ])?;
    let help = Submenu::with_items(app, "Help", true, &[&item("start", "Getting Started…", "")?, &item("news", "What’s New", "")?])?;
    Menu::with_items(app, &[&own, &file, &edit, &view, &operate, &window, &help])
}

fn main() {
    // Started by an AI's program, to talk to the LabCraft that is open.
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return labcraft_engine::mcp::relay();
    }
    let app = Arc::new(App::default());
    if let Err(e) = labcraft_engine::mcp::serve(app.clone()) {
        eprintln!("No AI can reach LabCraft: {e}");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .manage(tools::Tools::default())
        .menu(menu)
        // The window in front knows whether a text is being typed there.
        .on_menu_event(|app, e| {
            if e.id() == "firmware" {
                if let Err(m) = firmware(app) {
                    app.dialog().message(format!("Could not save the Arduino sketch: {m}")).show(|_| {});
                }
                return;
            }
            let front = if app.webview_windows().iter().any(|(l, w)| (l == "panel" || tools::owner_of(l) == Some(1)) && w.is_focused().unwrap_or(false)) { "panel" } else if app.get_webview_window("start").is_some_and(|w| w.is_focused().unwrap_or(false)) { "start" } else { "main" };
            let _ = app.emit_to(front, "menu", e.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![engine, read_program, write_program, windows, picture, tools::palette])
        .setup(|app| {
            // The page shows the windows, once it knows how large they must be.
            // Should it fail, they still have to come.
            let app = app.handle().clone();
            tools::prepare(&app);
            tools::watch_pointer(app.clone());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                if !seen(&app, "main") && !seen(&app, "start") {
                    let _ = show_start(&app);
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            // The panel only hides. Closing the diagram ends LabCraft, once the
            // page has asked about a program that is not saved.
            match e {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = match w.label() {
                        "panel" => w.hide(),
                        // Nothing else is open: that was all.
                        "start" if !seen(w.app_handle(), "main") => { end(w.app_handle(), &w.state::<Arc<App>>()); Ok(()) }
                        "start" => w.hide(),
                        "splash" => Ok(()),
                        l if l == tools::HELP || l.starts_with("tools-") => { tools::shut(w.app_handle(), l); Ok(()) }
                        _ => w.emit_to("main", "menu", "quit"),
                    };
                }
                WindowEvent::Focused(on) => tools::focused(w.app_handle(), w.label(), *on),
                WindowEvent::Moved(_) => tools::moved(w.app_handle(), w.label()),
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("LabCraft could not start");
}

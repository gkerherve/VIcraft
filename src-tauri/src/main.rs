// No console window beside the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod picture;
mod tools;
mod titlebar;

use vicraft_engine::api::App;
use serde_json::Value;
use std::sync::Arc;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult};
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewWindow, WindowEvent, Wry};

/// Off the window's thread: ending a program waits for its last step.
#[tauri::command]
async fn engine(app: State<'_, Arc<App>>, op: String, args: Value) -> Result<Value, String> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || app.call(&op, args)).await.map_err(|e| e.to_string())?
}

/// Until version 38 the program was called kLab, and its files .klab.
fn vicraft(path: &str) -> Result<&std::path::Path, String> {
    let p = std::path::Path::new(path);
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("vicraft") || e.eq_ignore_ascii_case("klab")) { Ok(p) } else { Err("VIcraft programs end in .vicraft.".into()) }
}

#[tauri::command]
async fn read_program(path: String) -> Result<String, String> {
    std::fs::read_to_string(vicraft(&path)?).map_err(|e| format!("Could not open {path}: {e}"))
}

/// Written beside it first, so that a failure cannot spoil the old file.
#[tauri::command]
async fn write_program(path: String, text: String, fresh: Option<bool>) -> Result<(), String> {
    let p = vicraft(&path)?;
    if fresh == Some(true) && p.exists() {
        return Err(format!("There is a file {path} already. Ask the user whether it may be replaced, then give replace: true."));
    }
    let new = p.with_extension("vicraft-new");
    std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, p)).map_err(|e| format!("Could not save {path}: {e}"))
}

/// What a window shows, as a PNG in base64; none where only the page itself can tell.
#[tauri::command]
async fn picture(app: AppHandle, window: String) -> Result<Option<String>, String> {
    let w = app.get_webview_window(&window).ok_or("no such window")?;
    tauri::async_runtime::spawn_blocking(move || picture::take(&w)).await.map_err(|e| e.to_string())?
}

/// Asks for a file ("open", "folder", "save") and gives its path; or whether to
/// save a program that will be left ("leave"): "save", "drop", or none to stay.
/// The question hangs on a window that can be seen: the diagram's may be put away.
#[tauri::command]
async fn choose(app: AppHandle, window: WebviewWindow, what: String, name: Option<String>, filters: Option<Vec<(String, Vec<String>)>>) -> Result<Option<String>, String> {
    let on = std::iter::once(window.label()).chain(["panel", "main", "project", "start"]).filter(|l| seen(&app, l)).find_map(|l| app.get_webview_window(l)).unwrap_or(window.clone());
    tauri::async_runtime::spawn_blocking(move || {
        if what == "leave" {
            let (save, drop) = ("Save", "Don’t Save");
            let r = app.dialog().message("Otherwise the changes since it was last saved are lost.").title(format!("Save “{}” before it closes?", name.unwrap_or_default())).kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::YesNoCancelCustom(save.into(), drop.into(), "Cancel".into())).parent(&on).blocking_show_with_result();
            return Ok(match r {
                MessageDialogResult::Yes => Some("save".into()),
                MessageDialogResult::No => Some("drop".into()),
                MessageDialogResult::Custom(s) if s == save => Some("save".into()),
                MessageDialogResult::Custom(s) if s == drop => Some("drop".into()),
                _ => None,
            });
        }
        let mut f = app.dialog().file().set_parent(&on);
        for (name, ends) in filters.iter().flatten() {
            f = f.add_filter(name, &ends.iter().map(String::as_str).collect::<Vec<_>>());
        }
        if let Some(name) = name {
            f = f.set_file_name(name);
        }
        let path = match what.as_str() { "folder" => f.blocking_pick_folder(), "save" => f.blocking_save_file(), _ => f.blocking_pick_file() };
        path.map(|p| p.into_path().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())).transpose()
    }).await.map_err(|e| e.to_string())?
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
        // The program is closed: back to Getting Started, which then has the keyboard.
        // With a project open, back to that.
        "close" => match app.get_webview_window("project").filter(|_| seen(&app, "project")) { Some(w) => w.set_focus(), None => show_start(&app) }.map(|_| put_away(&app, &["main", "panel", "probes"])),
        // Its page asks for this once it is drawn.
        "splash" => window.show(),
        _ => {
            let other = if window.label() == "main" { "panel" } else { "main" };
            app.get_webview_window(other).map_or(Ok(()), |w| w.show().and_then(|_| w.unminimize()).and_then(|_| w.set_focus()))
        }
    }.map_err(|e| e.to_string())
}

/// The windows of one sub-VI: its block diagram, "sub-<key>", and its front panel,
/// "subpanel-<key>". Their pages show themselves when there is something to see.
#[tauri::command]
async fn sub_window(app: AppHandle, window: WebviewWindow, what: String, key: String, w: f64, h: f64) -> Result<(), String> {
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_string() } else { format!("_{:x}", c as u32) }).collect();
    let (diagram, panel) = (format!("sub-{safe}"), format!("subpanel-{safe}"));
    let front = |w: &WebviewWindow| w.show().and_then(|_| w.unminimize()).and_then(|_| w.set_focus());
    match what.as_str() {
        "diagram" | "panel" => {
            let (label, page, title, least) = if what == "panel" { (&panel, "panel&", "Front Panel", (240.0, 180.0)) } else { (&diagram, "", "Block Diagram", (640.0, 420.0)) };
            if let Some(w) = app.get_webview_window(label) {
                return front(&w).map_err(|e| e.to_string());
            }
            let query: String = key.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            (|| {
                let f = window.scale_factor()?;
                let from: LogicalPosition<f64> = window.outer_position()?.to_logical(f);
                let (mut x, mut y, mut wide, mut high) = (from.x + 40.0, from.y + 40.0, if w > 0.0 { w.max(least.0) } else { 520.0 }, if h > 0.0 { h.max(least.1) } else { 420.0 });
                if let Some(m) = window.current_monitor()? {
                    let area = m.work_area();
                    let (at, size): (LogicalPosition<f64>, LogicalSize<f64>) = (area.position.to_logical(m.scale_factor()), area.size.to_logical(m.scale_factor()));
                    (wide, high) = (wide.min(size.width * 0.9), high.min(size.height * 0.9 - 28.0));
                    (x, y) = (x.min(at.x + size.width - wide).max(at.x), y.min(at.y + size.height - high - 28.0).max(at.y));
                }
                let made = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(format!("index.html?{page}sub={query}").into()))
                    .title(title).inner_size(wide, high).min_inner_size(least.0, least.1).position(x, y).visible(what == "panel")
                    .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled).build()?;
                if what == "panel" { made.set_focus() } else { Ok(()) }
            })()
        }
        "ready" => front(&window),
        "size" => window.set_size(LogicalSize::new(w, h)),
        "close" => {
            for l in [panel, diagram] {
                if let Some(w) = app.get_webview_window(&l) {
                    let _ = w.destroy();
                }
                tools::gone(&app, &l);
            }
            Ok(())
        }
        _ => Ok(()),
    }.map_err(|e| e.to_string())
}

/// The probes' window. `place` is where the user had it: x, y, width, height.
#[tauri::command]
async fn probe_window(app: AppHandle, window: WebviewWindow, show: bool, place: Option<[f64; 4]>) -> Result<(), String> {
    (|| {
        if let Some(w) = app.get_webview_window("probes") {
            return if !show { w.hide() } else if w.is_visible()? { Ok(()) } else { w.show() };
        }
        if !show {
            return Ok(());
        }
        let on_a_screen = |p: &[f64; 4]| app.available_monitors().is_ok_and(|l| l.iter().any(|m| {
            let (at, s): (LogicalPosition<f64>, LogicalSize<f64>) = (m.position().to_logical(m.scale_factor()), m.size().to_logical(m.scale_factor()));
            p[0] > at.x - p[2] + 80.0 && p[0] < at.x + s.width - 80.0 && p[1] >= at.y && p[1] < at.y + s.height - 60.0
        }));
        let [x, y, w, h] = match place.filter(on_a_screen) {
            Some(p) => p,
            None => {
                let f = window.scale_factor()?;
                let (at, s): (LogicalPosition<f64>, LogicalSize<f64>) = (window.outer_position()?.to_logical(f), window.outer_size()?.to_logical(f));
                [at.x + (s.width - 400.0).max(20.0), at.y + (s.height - 380.0).max(60.0), 360.0, 300.0]
            }
        };
        let w = tauri::WebviewWindowBuilder::new(&app, "probes", tauri::WebviewUrl::App("index.html?probes".into()))
            .title("Probes").inner_size(w, h).min_inner_size(220.0, 110.0).position(x, y).focused(false).always_on_top(true).skip_taskbar(true).minimizable(false).maximizable(false)
            .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled).build()?;
        tools::follow(&app, &w)
    })().map_err(|e| e.to_string())
}

/// The project's window, or the one that is there, with another project.
#[tauri::command]
async fn project_window(app: AppHandle, path: String) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("project") {
        return w.emit_to("project", "project", path).and_then(|_| w.show()).and_then(|_| w.unminimize()).and_then(|_| w.set_focus()).map(|_| put_away(&app, &["start"])).map_err(|e| e.to_string());
    }
    let query: String = path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    tauri::WebviewWindowBuilder::new(&app, "project", tauri::WebviewUrl::App(format!("index.html?project={query}").into()))
        .title("Project").inner_size(560.0, 620.0).min_inner_size(420.0, 260.0).build().map(|_| put_away(&app, &["start"])).map_err(|e| e.to_string())
}

/// A question with a yes and a Cancel.
#[tauri::command]
async fn sure(app: AppHandle, window: WebviewWindow, title: String, text: String, yes: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || app.dialog().message(text).title(title).kind(MessageDialogKind::Warning).buttons(MessageDialogButtons::OkCancelCustom(yes, "Cancel".into())).parent(&window).blocking_show()).await.map_err(|e| e.to_string())
}

/// What makes this an application built from a program; nothing in VIcraft itself.
struct Card(Option<Value>);
#[tauri::command]
fn card(card: State<'_, Card>) -> Result<Value, String> {
    card.0.clone().ok_or("This is VIcraft itself.".into())
}
/// Such an application's window, as large as what is in it.
#[tauri::command]
async fn fit(app: AppHandle, window: WebviewWindow, w: f64, h: f64, dark: bool) -> Result<(), String> {
    (|| {
        app.set_theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
        let (mut w, mut h) = (w.max(240.0), h.max(120.0));
        if let Some(m) = window.current_monitor()? {
            let most: LogicalSize<f64> = m.work_area().size.to_logical(m.scale_factor());
            (w, h) = (w.min(most.width * 0.9), h.min(most.height * 0.9 - 28.0));
        }
        // As in `arrange`: a size may have the title bar in it.
        let bar = if window.outer_size()?.height > window.inner_size()?.height { 0.0 } else { 28.0 };
        window.set_size(LogicalSize::new(w, h + bar))?;
        window.center()?;
        window.show()?;
        window.set_focus()
    })().map_err(|e: tauri::Error| e.to_string())
}
#[tauri::command]
fn leave(app: AppHandle, engine: State<'_, Arc<App>>, card: State<'_, Card>) {
    if card.0.is_some() { end(&app, &engine) }
}
/// Runs an application built from a program: one window, and no more menus than it needs.
fn play(own: Value) {
    let name = own["name"].as_str().unwrap_or("Application").to_string();
    let mut context = tauri::generate_context!();
    let config = context.config_mut();
    config.product_name = Some(name.clone());
    config.version = own["version"].as_str().map(str::to_string);
    if let Some(id) = own["id"].as_str() { config.identifier = id.into() }
    config.app.windows.retain(|w| w.label == "main");
    for w in &mut config.app.windows {
        w.title = name.clone();
        w.url = tauri::WebviewUrl::App("index.html?player".into());
        (w.min_width, w.min_height) = (Some(240.0), Some(120.0));
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(App::default()))
        .manage(Card(Some(own)))
        .menu(move |app| {
            let item = |id: &str, text: &str, keys: &str| MenuItem::with_id(app, id, text, true, Some(keys));
            let first = Submenu::with_items(app, &name, true, &[&PredefinedMenuItem::hide(app, None)?, &PredefinedMenuItem::hide_others(app, None)?, &PredefinedMenuItem::separator(app)?, &item("quit", &format!("Quit {name}"), "CmdOrCtrl+Q")?])?;
            let edit = Submenu::with_items(app, "Edit", true, &[&PredefinedMenuItem::cut(app, None)?, &PredefinedMenuItem::copy(app, None)?, &PredefinedMenuItem::paste(app, None)?, &PredefinedMenuItem::select_all(app, None)?])?;
            let operate = Submenu::with_items(app, "Operate", true, &[&item("run", "Run", "CmdOrCtrl+R")?, &item("pause", "Pause / Go On", "CmdOrCtrl+P")?, &item("abort", "Stop", "CmdOrCtrl+.")?])?;
            Menu::with_items(app, &[&first, &edit, &operate])
        })
        .on_menu_event(|app, e| if e.id() == "quit" { end(app, &app.state::<Arc<App>>()) } else { let _ = app.emit_to("main", "menu", e.id().as_ref()); })
        .invoke_handler(tauri::generate_handler![engine, choose, card, fit, leave])
        .setup(|app| {
            // Should the page fail, the window still has to come.
            let app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                if let Some(w) = app.get_webview_window("main").filter(|w| !w.is_visible().unwrap_or(true)) { let _ = w.show(); }
            });
            Ok(())
        })
        .on_window_event(|w, e| if let WindowEvent::CloseRequested { .. } = e { end(w.app_handle(), &w.state::<Arc<App>>()) })
        .run(context)
        .expect("The application could not start");
}

/// Puts the Arduino sketch in Documents/VIcraft and shows its folder.
fn firmware(app: &AppHandle) -> Result<(), String> {
    let dir = app.path().document_dir().map_err(|e| e.to_string())?.join("VIcraft").join("VIcraft_Arduino");
    let sketch = include_str!("../../firmware/VIcraft_Arduino/VIcraft_Arduino.ino");
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("VIcraft_Arduino.ino"), sketch)).map_err(|e| e.to_string())?;
    let show = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(show).arg(&dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str, keys: &str| MenuItem::with_id(app, id, text, true, if keys.is_empty() { None } else { Some(keys) });
    let line = || PredefinedMenuItem::separator(app);
    let own = Submenu::with_items(app, "VIcraft", true, &[
        &PredefinedMenuItem::about(app, None, Some(AboutMetadata::default()))?, &line()?,
        &PredefinedMenuItem::hide(app, None)?, &PredefinedMenuItem::hide_others(app, None)?, &line()?, &item("quit", "Quit VIcraft", "CmdOrCtrl+Q")?,
    ])?;
    let file = Submenu::with_items(app, "File", true, &[
        &item("new", "New", "CmdOrCtrl+N")?, &item("open", "Open…", "CmdOrCtrl+O")?, &line()?, &item("project-new", "New Project…", "")?, &item("project-open", "Open Project…", "")?, &item("build", "Build Application…", "")?, &line()?, &item("close", "Close", "CmdOrCtrl+W")?, &item("save", "Save", "CmdOrCtrl+S")?, &item("save-as", "Save As…", "CmdOrCtrl+Shift+S")?, &item("save-vi", "Save a Copy as LabVIEW VI…", "")?,
    ])?;
    let edit = Submenu::with_items(app, "Edit", true, &[
        &item("undo", "Undo", "CmdOrCtrl+Z")?, &item("redo", "Redo", "CmdOrCtrl+Shift+Z")?, &line()?,
        &PredefinedMenuItem::cut(app, None)?, &PredefinedMenuItem::copy(app, None)?, &PredefinedMenuItem::paste(app, None)?, &line()?,
        &item("select-all", "Select All", "CmdOrCtrl+A")?, &item("duplicate", "Duplicate", "CmdOrCtrl+D")?, &item("broken", "Remove Broken Wires", "CmdOrCtrl+B")?, &item("clean-up", "Clean Up Diagram", "CmdOrCtrl+U")?, &item("align", "Align", "")?, &item("clean-align", "Clean Up and Align", "")?, &line()?,
        &item("subvi", "Create Sub-VI from Selection", "")?, &item("icon", "Edit Icon…", "")?, &item("back", "Close the Sub-VI", "")?,
    ])?;
    let operate = Submenu::with_items(app, "Operate", true, &[
        &item("run", "Run", "CmdOrCtrl+R")?, &item("pause", "Pause / Go On", "CmdOrCtrl+P")?, &item("step", "Step Into", "F11")?, &item("step-over", "Step Over", "F10")?, &item("step-out", "Step Out", "Shift+F11")?, &item("abort", "Stop", "CmdOrCtrl+.")?, &line()?, &item("highlight", "Highlight Execution", "")?, &item("retain", "Retain Wire Values", "")?, &line()?, &item("firmware", "Get the Arduino Sketch…", "")?,
    ])?;
    let view = Submenu::with_items(app, "View", true, &[
        &item("zoom-in", "Zoom In", "CmdOrCtrl+=")?, &item("zoom-out", "Zoom Out", "CmdOrCtrl+-")?, &item("zoom-all", "Show All of the Diagram", "CmdOrCtrl+0")?, &line()?, &item("palette", "Floating Palette", "CmdOrCtrl+K")?, &item("help", "Help Window", "Ctrl+H")?, &item("grid", "Snap to Grid", "CmdOrCtrl+G")?,
    ])?;
    let window = Submenu::with_items(app, "Window", true, &[
        &item("mcp", "Connect an AI…", "")?, &line()?, &item("switch", "Show Front Panel / Block Diagram", "CmdOrCtrl+E")?, &item("tile", "Fit Both Windows, Side by Side", "CmdOrCtrl+T")?, &line()?, &PredefinedMenuItem::minimize(app, None)?,
    ])?;
    let help = Submenu::with_items(app, "Help", true, &[&item("start", "Getting Started…", "")?, &item("examples", "Find Examples…", "")?, &item("news", "What’s New", "")?])?;
    Menu::with_items(app, &[&own, &file, &edit, &view, &operate, &window, &help])
}

fn main() {
    if let Some(card) = std::env::current_exe().ok().and_then(|p| vicraft_engine::project::inside(&p)) {
        return play(card);
    }
    // Started by an AI's program, to talk to the VIcraft that is open.
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return vicraft_engine::mcp::relay();
    }
    let app = Arc::new(App::default());
    if let Err(e) = vicraft_engine::mcp::serve(app.clone()) {
        eprintln!("No AI can reach VIcraft: {e}");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .manage(Card(None))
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
            let focused = app.webview_windows().into_iter().find(|(_, w)| w.is_focused().unwrap_or(false)).map(|(l, _)| l);
            // The same as the window's own button.
            if e.id() == "close" {
                if let Some(w) = focused.and_then(|l| app.get_webview_window(&l)) {
                    let _ = w.close();
                }
                return;
            }
            let front = match focused {
                Some(l) if tools::owner_of(&l).is_some() => tools::front(app, tools::owner_of(&l).unwrap_or(0)),
                Some(l) if l == "probes" => tools::front(app, 0),
                Some(l) if l != tools::HELP && l != "splash" => l,
                _ => "main".into(),
            };
            let _ = app.emit_to(front.as_str(), "menu", e.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![engine, read_program, write_program, windows, sub_window, probe_window, project_window, sure, card, leave, choose, picture, tools::palette])
        .setup(|app| {
            // The page shows the windows, once it knows how large they must be.
            // Should it fail, they still have to come.
            let app = app.handle().clone();
            tools::prepare(&app);
            tools::watch_pointer(app.clone());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                if !seen(&app, "main") && !seen(&app, "panel") && !seen(&app, "start") && !seen(&app, "project") {
                    let _ = show_start(&app);
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            // As in LabVIEW: the front panel closes the program, once the page has
            // asked whether to save it. A block diagram is only put away.
            match e {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let app = w.app_handle();
                    let hide = |panel: &str| w.hide().map(|_| {
                        tools::sync(app);
                        if let Some(p) = app.get_webview_window(panel) { let _ = p.set_focus(); }
                    });
                    let _ = match w.label() {
                        "main" if seen(app, "panel") => hide("panel"),
                        "main" | "panel" => w.emit_to("main", "menu", "close"),
                        // Nothing else is open: that was all.
                        "start" if !["main", "panel", "project"].iter().any(|l| seen(app, l)) => { end(w.app_handle(), &w.state::<Arc<App>>()); Ok(()) }
                        "start" => w.hide(),
                        // Its changes are saved already.
                        "project" => { let r = if seen(app, "main") || seen(app, "panel") { Ok(()) } else { show_start(app) }; r.and_then(|_| app.get_webview_window("project").map_or(Ok(()), |w| w.destroy())) }
                        "splash" => Ok(()),
                        // As in LabVIEW: closed, there are no probes any more.
                        "probes" => w.emit("probe-ask", serde_json::json!({ "do": "clear" })).and_then(|_| w.hide()),
                        l if l.starts_with("subpanel-") => w.emit_to(l.replacen("subpanel-", "sub-", 1), "menu", "back"),
                        l if l.starts_with("sub-") => { let panel = l.replacen("sub-", "subpanel-", 1); if seen(app, &panel) { hide(&panel) } else { w.emit_to(l, "menu", "back") } }
                        l if l == tools::HELP || l.starts_with("tools-") => { tools::shut(w.app_handle(), l); Ok(()) }
                        _ => Ok(()),
                    };
                }
                WindowEvent::Focused(on) => {
                    // Help in the title bar of a program's windows, on a Mac.
                    #[cfg(target_os = "macos")]
                    if *on && (matches!(w.label(), "main" | "panel") || w.label().starts_with("sub")) && let Some(q) = w.app_handle().get_webview_window(w.label()) {
                        let _ = w.app_handle().run_on_main_thread(move || titlebar::add(&q));
                    }
                    tools::focused(w.app_handle(), w.label(), *on)
                }
                WindowEvent::Moved(_) => tools::moved(w.app_handle(), w.label()),
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("VIcraft could not start");
}

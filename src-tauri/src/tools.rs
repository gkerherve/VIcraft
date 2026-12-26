//! The palettes as windows of their own: "tools-main" (Functions) belongs to the
//! block diagram, "tools-panel" (Controls) to the front panel. Each is there while
//! its own window is the one worked in, above it, and gone while another program is.
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

const OWNERS: [&str; 2] = ["main", "panel"];
pub const WIDTH: f64 = 200.0;

#[derive(Default)]
struct Now {
    /// Wanted by the user, for each of the owners.
    open: [bool; 2],
    /// Put somewhere by hand: stays there.
    placed: [bool; 2],
    /// The owner worked in.
    active: usize,
    /// Another program is in front.
    away: bool,
}
#[derive(Default)]
pub struct Tools(Mutex<Now>);

fn tools(app: &AppHandle, k: usize) -> Option<WebviewWindow> {
    app.get_webview_window(&format!("tools-{}", OWNERS[k]))
}
fn owner_of(label: &str) -> Option<usize> {
    OWNERS.iter().position(|o| label.strip_prefix("tools-") == Some(o))
}

/// Shows and hides them as they should be. Showing one takes the keyboard on
/// some systems, so that is given back.
fn sync(app: &AppHandle) {
    let state = app.state::<Tools>();
    let want: [bool; 2] = {
        let n = state.0.lock().unwrap();
        [0, 1].map(|k| n.open[k] && n.active == k && !n.away)
    };
    for k in [0, 1] {
        let (Some(w), Some(owner)) = (tools(app, k), app.get_webview_window(OWNERS[k])) else { continue };
        let want = want[k] && owner.is_visible().unwrap_or(false);
        if want == w.is_visible().unwrap_or(false) {
            continue;
        }
        if want {
            let _ = w.show();
            let _ = owner.set_focus();
        } else {
            let _ = w.hide();
        }
    }
}

pub fn focused(app: &AppHandle, label: &str, on: bool) {
    if on {
        {
            let state = app.state::<Tools>();
            let mut n = state.0.lock().unwrap();
            n.away = false;
            if let Some(k) = OWNERS.iter().position(|o| *o == label) {
                n.active = k;
            }
        }
        return sync(app);
    }
    // Perhaps only on the way from one of kLab's windows to another.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        if app.webview_windows().values().any(|w| w.is_focused().unwrap_or(false)) {
            return;
        }
        app.state::<Tools>().0.lock().unwrap().away = true;
        sync(&app);
    });
}

/// Moved by hand: the page keeps the place for the next time.
pub fn moved(app: &AppHandle, label: &str) {
    let (Some(k), Some(w)) = (owner_of(label), app.get_webview_window(label)) else { return };
    if app.state::<Tools>().0.lock().unwrap().placed[k] {
        if let (Ok(p), Ok(s)) = (w.outer_position(), w.scale_factor()) {
            let p: LogicalPosition<f64> = p.to_logical(s);
            let _ = app.emit_to(label, "tools", json!({ "t": "moved", "x": p.x, "y": p.y }));
        }
    }
}

/// Beside its window, if it was not put elsewhere.
pub fn beside(app: &AppHandle, owner: &str, x: f64, y: f64) {
    let Some(k) = OWNERS.iter().position(|o| *o == owner) else { return };
    if !app.state::<Tools>().0.lock().unwrap().placed[k] {
        if let Some(w) = tools(app, k) {
            let _ = w.set_position(LogicalPosition::new(x, y));
        }
    }
}

/// A page is not told of the pointer while another window has the keyboard.
pub fn watch_pointer(app: AppHandle) {
    std::thread::spawn(move || {
        let mut inside = [false; 2];
        loop {
            std::thread::sleep(Duration::from_millis(80));
            let k = { let s = app.state::<Tools>(); let n = s.0.lock().unwrap(); if n.away || !n.open[n.active] { continue } n.active };
            let Some(w) = tools(&app, k) else { continue };
            let (Ok(true), Ok(false), Ok(c), Ok(p), Ok(size), Ok(f)) = (w.is_visible(), w.is_focused(), app.cursor_position(), w.outer_position(), w.outer_size(), w.scale_factor()) else { continue };
            let (x, y) = ((c.x - p.x as f64) / f, (c.y - p.y as f64) / f);
            let on = x >= 0.0 && y >= 0.0 && x < size.width as f64 / f && y < size.height as f64 / f;
            if on || inside[k] {
                let _ = app.emit_to(w.label(), "tools", json!({ "t": "at", "x": x, "y": y }));
            }
            inside[k] = on;
        }
    });
}

#[tauri::command]
pub async fn palette(app: AppHandle, window: WebviewWindow, what: String, x: f64, y: f64, tool: Option<Value>) -> Result<(), String> {
    let label = window.label().to_string();
    // The owner itself, or its palette.
    let Some(k) = owner_of(&label).or(OWNERS.iter().position(|o| *o == label)) else { return Ok(()) };
    let (Some(w), Some(owner)) = (tools(&app, k), app.get_webview_window(OWNERS[k])) else { return Ok(()) };
    let state = app.state::<Tools>();
    match what.as_str() {
        "show" | "hide" => {
            state.0.lock().unwrap().open[k] = what == "show";
            sync(&app);
            Ok(())
        }
        "find" => {
            state.0.lock().unwrap().open[k] = true;
            sync(&app);
            let _ = w.emit_to(w.label(), "tools", json!({ "t": "find" }));
            w.set_focus()
        }
        "front" => owner.set_focus(),
        "grab" => {
            state.0.lock().unwrap().placed[k] = true;
            w.start_dragging()
        }
        // Where it was the last time, if that screen is still there.
        "move" => {
            let there = app.available_monitors().map_err(|e| e.to_string())?.iter().any(|m| {
                let (p, s): (LogicalPosition<f64>, LogicalSize<f64>) = (m.position().to_logical(m.scale_factor()), m.size().to_logical(m.scale_factor()));
                x > p.x - WIDTH / 2.0 && x < p.x + s.width - WIDTH / 2.0 && y >= p.y && y < p.y + s.height - 60.0
            });
            if !there {
                return Ok(());
            }
            state.0.lock().unwrap().placed[k] = true;
            w.set_position(LogicalPosition::new(x, y))
        }
        "size" => w.set_size(LogicalSize::new(WIDTH, y.clamp(60.0, 900.0))),
        // A tool carried by the pointer over the owner's window.
        "drag" | "drop" => (|| {
            let (c, p, f) = (app.cursor_position()?, owner.outer_position()?, owner.scale_factor()?);
            let size: LogicalSize<f64> = owner.outer_size()?.to_logical(f);
            app.emit_to(OWNERS[k], "tools", json!({ "do": what, "tool": tool, "x": (c.x - p.x as f64) / f, "y": (c.y - p.y as f64) / f, "h": size.height }))?;
            if what == "drop" { owner.set_focus() } else { Ok(()) }
        })(),
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())
}

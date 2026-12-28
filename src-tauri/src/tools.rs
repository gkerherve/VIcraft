//! The palettes as windows of their own: "tools-main" (Functions) belongs to the
//! block diagram, "tools-panel" (Controls) to the front panel. Each group opens in
//! one more, "tools-main-3", beside it; that goes when the next opens, unless it is
//! pinned. All are there while their own window is the one worked in, above it, and
//! gone while another program is in front.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const OWNERS: [&str; 2] = ["main", "panel"];
pub const WIDTH: f64 = 200.0;
/// The help: one window for both owners.
pub const HELP: &str = "help";
const HELP_WIDTH: f64 = 330.0;

#[derive(Default, Clone)]
struct Win {
    /// Wanted by the user.
    open: bool,
    /// The page has told its height.
    ready: bool,
    /// Put somewhere by hand: stays there.
    placed: bool,
    /// Where the user has the help, and where it is while it is too high for that.
    home: Option<(f64, f64)>,
    lifted: Option<f64>,
    /// A group that stays when another is opened.
    pinned: bool,
    /// Called to the pointer by a right click: whether it was open before, and where.
    summoned: Option<(bool, Option<(f64, f64)>)>,
}
#[derive(Default)]
struct Now {
    wins: BTreeMap<String, Win>,
    /// The owner worked in.
    active: usize,
    /// The windows in front of each kind: a sub-VI has its own.
    front: [Option<String>; 2],
    /// Another program is in front.
    away: bool,
}
impl Now {
    fn of(&mut self, label: &str) -> &mut Win {
        self.wins.entry(label.to_string()).or_default()
    }
    fn wanted(&self, label: &str) -> bool {
        if label == HELP {
            return self.wins.get(HELP).is_some_and(|w| w.open && w.ready) && !self.away;
        }
        let (Some(k), Some(w)) = (owner_of(label), self.wins.get(label)) else { return false };
        let first = self.wins.get(&first(k)).is_some_and(|w| w.open);
        w.open && w.ready && !self.away && self.active == k && (w.pinned || first)
    }
    /// The groups of an owner that are open but not pinned.
    fn loose(&self, k: usize) -> Vec<String> {
        self.wins.iter().filter(|(l, w)| is_group(l) && owner_of(l) == Some(k) && w.open && !w.pinned).map(|(l, _)| l.clone()).collect()
    }
}
#[derive(Default)]
pub struct Tools(Mutex<Now>);

fn first(k: usize) -> String {
    format!("tools-{}", OWNERS[k])
}
/// Of a palette's label.
pub fn owner_of(label: &str) -> Option<usize> {
    let of = label.strip_prefix("tools-")?.split('-').next()?;
    OWNERS.iter().position(|o| *o == of)
}
/// Which kind of window this is: a block diagram or a front panel.
fn kind_of(label: &str) -> Option<usize> {
    OWNERS.iter().position(|o| *o == label).or(label.starts_with("sub-").then_some(0)).or(label.starts_with("subpanel-").then_some(1))
}
/// The window that the palette of this kind works for now.
pub fn front(app: &AppHandle, k: usize) -> String {
    now(app, |n| n.front[k].clone()).filter(|l| app.get_webview_window(l).is_some()).unwrap_or(OWNERS[k].into())
}
/// A sub-VI's window goes.
pub fn gone(app: &AppHandle, label: &str) {
    now(app, |n| n.front.iter_mut().for_each(|f| if f.as_deref() == Some(label) { *f = None }));
    sync(app);
}
fn is_group(label: &str) -> bool {
    label.matches('-').count() > 1
}
fn now<T>(app: &AppHandle, f: impl FnOnce(&mut Now) -> T) -> T {
    f(&mut app.state::<Tools>().0.lock().unwrap())
}

/// What the Mac's own windows can do and Tauri's cannot: come up without taking
/// the keyboard, and take it without bringing the whole program to the front.
#[cfg(target_os = "macos")]
mod native {
    use objc2::{msg_send, runtime::AnyObject};
    use tauri::WebviewWindow;

    /// Only from the main thread.
    fn with(w: &WebviewWindow, f: impl Fn(&AnyObject)) {
        if let Ok(p) = w.ns_window() {
            // The window lives as long as its handle, and this is its own thread.
            if let Some(o) = unsafe { (p as *const AnyObject).as_ref() } {
                f(o)
            }
        }
    }
    /// Gone by itself while another program is in front.
    pub fn prepare(w: &WebviewWindow) {
        with(w, |o| unsafe { let _: () = msg_send![o, setHidesOnDeactivate: true]; });
    }
    pub fn show(w: &WebviewWindow) {
        with(w, |o| unsafe { let _: () = msg_send![o, orderFront: std::ptr::null::<AnyObject>()]; });
    }
    pub fn key(w: &WebviewWindow) {
        with(w, |o| unsafe { let _: () = msg_send![o, makeKeyWindow]; });
    }
}
#[cfg(not(target_os = "macos"))]
mod native {
    use tauri::WebviewWindow;
    pub fn prepare(_: &WebviewWindow) {}
    pub fn show(w: &WebviewWindow) {
        let _ = w.show();
    }
    pub fn key(w: &WebviewWindow) {
        let _ = w.set_focus();
    }
}

/// The probes' window: gone with VIcraft when another program is in front.
pub fn follow(app: &AppHandle, w: &WebviewWindow) -> tauri::Result<()> {
    let w = w.clone();
    app.run_on_main_thread(move || native::prepare(&w))
}

pub fn prepare(app: &AppHandle) {
    [first(0), first(1), HELP.into()].iter().filter_map(|l| app.get_webview_window(l)).for_each(|w| native::prepare(&w));
}

/// Shows and hides them as they should be. This must never give a window the
/// keyboard: that is an event which leads here again, and two windows would
/// take it from each other for ever.
pub fn sync(app: &AppHandle) {
    let me = app.clone();
    let _ = app.run_on_main_thread(move || {
        let all: Vec<(String, bool)> = now(&me, |n| n.wins.keys().map(|l| (l.clone(), n.wanted(l))).collect());
        for (label, want) in all {
            let Some(w) = me.get_webview_window(&label) else { continue };
            let there = |o: &str| me.get_webview_window(o).is_some_and(|o| o.is_visible().unwrap_or(false));
            let want = want && match owner_of(&label) { Some(k) => there(&front(&me, k)), None => OWNERS.iter().any(|o| there(o)) };
            if want != w.is_visible().unwrap_or(false) {
                if want { native::show(&w) } else { let _ = w.hide(); }
            }
        }
    });
}
/// Gives a window the keyboard, if VIcraft is the program in front.
fn key(app: &AppHandle, w: &WebviewWindow) -> tauri::Result<()> {
    let w = w.clone();
    app.run_on_main_thread(move || native::key(&w))
}

pub fn focused(app: &AppHandle, label: &str, on: bool) {
    if on {
        now(app, |n| {
            // No palette lies over Getting Started.
            n.away = matches!(label, "start" | "splash" | "project");
            if let Some(k) = kind_of(label) {
                n.active = k;
                n.front[k] = Some(label.into());
            }
        });
        return sync(app);
    }
    // A Mac takes them away by itself.
    if cfg!(target_os = "macos") {
        return;
    }
    // Perhaps only on the way from one of VIcraft's windows to another.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        if app.webview_windows().values().any(|w| w.is_focused().unwrap_or(false)) {
            return;
        }
        now(&app, |n| n.away = true);
        sync(&app);
    });
}

fn place(w: &WebviewWindow) -> Option<LogicalPosition<f64>> {
    Some(w.outer_position().ok()?.to_logical(w.scale_factor().ok()?))
}

/// Moved by hand: the page of a palette keeps the place for the next time.
pub fn moved(app: &AppHandle, label: &str) {
    if label == HELP {
        let Some(p) = app.get_webview_window(HELP).and_then(|w| place(&w)) else { return };
        let by_hand = now(app, |n| {
            let w = n.of(HELP);
            // Lifted by `help_fits`, not moved.
            if !w.placed || w.lifted.is_some_and(|y| (y - p.y).abs() < 1.5) {
                return false;
            }
            w.home = Some((p.x, p.y));
            true
        });
        if by_hand {
            let _ = app.emit_to(HELP, "tools", json!({ "t": "moved", "x": p.x, "y": p.y }));
        }
        return;
    }
    // The groups opened from a palette go with it.
    if let Some(k) = owner_of(label).filter(|_| !is_group(label)) {
        let open: Vec<String> = now(app, |n| n.wins.iter().filter(|(l, w)| is_group(l) && owner_of(l) == Some(k) && w.open && !w.placed).map(|(l, _)| l.clone()).collect());
        if let Some(at) = group_place(app, k) {
            open.iter().filter_map(|l| app.get_webview_window(l)).for_each(|w| { let _ = w.set_position(at); });
        }
    }
    if owner_of(label).is_none() || is_group(label) || !now(app, |n| n.of(label).placed) {
        return;
    }
    if let Some(p) = app.get_webview_window(label).and_then(|w| place(&w)) {
        let _ = app.emit_to(label, "tools", json!({ "t": "moved", "x": p.x, "y": p.y }));
    }
}

/// Beside its window, if it was not put elsewhere.
pub fn beside(app: &AppHandle, owner: &str, x: f64, y: f64) {
    let label = format!("tools-{owner}");
    if !now(app, |n| n.of(&label).placed) {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.set_position(LogicalPosition::new(x, y));
        }
    }
}

/// A Mac keeps the lower edge when a window's height changes; its title has to stay.
fn grow_down(w: &WebviewWindow, high: f64) -> tauri::Result<()> {
    let at = place(w);
    w.set_size(LogicalSize::new(WIDTH, high))?;
    at.map_or(Ok(()), |p| w.set_position(p))
}

/// As high as what it tells, and all of it on the screen: near the bottom it
/// goes up for a long text and comes back after.
fn help_fits(app: &AppHandle, w: &WebviewWindow, high: f64) -> tauri::Result<()> {
    w.set_size(LogicalSize::new(HELP_WIDTH, high))?;
    let home = now(app, |n| n.of(HELP).home);
    let on = |m: &tauri::Monitor, (x, y): (f64, f64)| {
        let (a, s): (LogicalPosition<f64>, LogicalSize<f64>) = (m.position().to_logical(m.scale_factor()), m.size().to_logical(m.scale_factor()));
        let x = x + HELP_WIDTH / 2.0;
        x >= a.x && x < a.x + s.width && y >= a.y && y < a.y + s.height
    };
    let all = app.available_monitors()?;
    let Some(m) = home.and_then(|p| all.into_iter().find(|m| on(m, p))).or(app.primary_monitor()?) else { return Ok(()) };
    let area = m.work_area();
    let (a, s): (LogicalPosition<f64>, LogicalSize<f64>) = (area.position.to_logical(m.scale_factor()), area.size.to_logical(m.scale_factor()));
    // Not put anywhere yet: in the lower right corner.
    let at = home.unwrap_or((a.x + s.width - HELP_WIDTH - 12.0, a.y + s.height - 90.0));
    let y = at.1.min(a.y + s.height - high - 8.0).max(a.y);
    now(app, |n| {
        let w = n.of(HELP);
        w.home = Some(at);
        w.lifted = Some(y);
    });
    w.set_position(LogicalPosition::new(at.0, y))
}

/// The close button of the system, or of the page.
pub fn shut(app: &AppHandle, label: &str) {
    if label == HELP {
        let _ = app.emit_to(OWNERS[0], "tools", json!({ "do": "close-help" }));
    } else if is_group(label) {
        now(app, |n| *n.of(label) = Win { ready: true, ..Win::default() });
        sync(app);
    } else if let Some(k) = owner_of(label) {
        let _ = app.emit_to(front(app, k).as_str(), "tools", json!({ "do": "close" }));
    }
}

/// Beside its palette, on the side where there is room.
fn group_place(app: &AppHandle, k: usize) -> Option<LogicalPosition<f64>> {
    let p = app.get_webview_window(&first(k))?;
    let (from, m) = (place(&p)?, p.current_monitor().ok()??);
    let edge = m.position().to_logical::<f64>(m.scale_factor()).x + m.size().to_logical::<f64>(m.scale_factor()).width;
    let right = from.x + WIDTH + 4.0;
    Some(LogicalPosition::new(if right + WIDTH <= edge { right } else { from.x - WIDTH - 4.0 }, from.y))
}

/// Opens a group in its own window beside the palette; once more closes it.
fn group(app: &AppHandle, k: usize, name: &str, number: u64) -> tauri::Result<()> {
    let label = format!("{}-{number}", first(k));
    let was = now(app, |n| n.of(&label).clone());
    if was.open && was.pinned {
        return Ok(());
    }
    now(app, |n| n.loose(k).iter().for_each(|l| n.of(l).open = false));
    if was.open {
        sync(app);
        return Ok(());
    }
    let w = match app.get_webview_window(&label) {
        Some(w) => w,
        None => {
            let of = if k == 0 { "diagram" } else { "panel" };
            let name = name.replace('&', "%26").replace(' ', "%20").replace('/', "%2F");
            let w = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(format!("index.html?palette={of}&group={name}&owner={}", front(app, k)).into()))
                .title("VIcraft").inner_size(WIDTH, 120.0).decorations(false).resizable(false).maximizable(false).minimizable(false)
                .always_on_top(true).skip_taskbar(true).accept_first_mouse(true).visible(false).focused(false)
                .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled).build()?;
            let mine = w.clone();
            app.run_on_main_thread(move || native::prepare(&mine))?;
            w
        }
    };
    if let Some(at) = group_place(app, k) {
        w.set_position(at)?;
    }
    now(app, |n| n.of(&label).open = true);
    sync(app);
    Ok(())
}

/// A page is not told of the pointer while another window has the keyboard.
pub fn watch_pointer(app: AppHandle) {
    std::thread::spawn(move || {
        let mut inside = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(80));
            let shown: Vec<String> = now(&app, |n| n.wins.keys().filter(|l| *l != HELP && n.wanted(l)).cloned().collect());
            if shown.is_empty() {
                continue;
            }
            let Ok(c) = app.cursor_position() else { continue };
            for label in shown {
                let Some(w) = app.get_webview_window(&label) else { continue };
                let (Ok(true), Ok(false), Ok(p), Ok(size), Ok(f)) = (w.is_visible(), w.is_focused(), w.outer_position(), w.outer_size(), w.scale_factor()) else { continue };
                let (x, y) = ((c.x - p.x as f64) / f, (c.y - p.y as f64) / f);
                let on = x >= 0.0 && y >= 0.0 && x < size.width as f64 / f && y < size.height as f64 / f;
                if on || inside == label {
                    let _ = app.emit_to(&label, "tools", json!({ "t": "at", "x": x, "y": y }));
                    inside = if on { label } else { String::new() };
                }
            }
        }
    });
}

#[tauri::command]
pub async fn palette(app: AppHandle, window: WebviewWindow, what: String, x: f64, y: f64, tool: Option<Value>) -> Result<(), String> {
    let label = window.label().to_string();
    // The owner itself, or one of its palettes.
    let Some(k) = owner_of(&label).or(kind_of(&label)).or((label == HELP).then(|| now(&app, |n| n.active))) else { return Ok(()) };
    let (Some(own), Some(owner)) = (app.get_webview_window(&first(k)), app.get_webview_window(&front(&app, k))) else { return Ok(()) };
    match what.as_str() {
        "show" | "hide" => {
            now(&app, |n| {
                n.of(&first(k)).open = what == "show";
                if what == "hide" {
                    n.loose(k).iter().for_each(|l| n.of(l).open = false);
                }
            });
            sync(&app);
            Ok(())
        }
        "find" => {
            now(&app, |n| n.of(&first(k)).open = true);
            sync(&app);
            let _ = app.emit_to(own.label(), "tools", json!({ "t": "find" }));
            key(&app, &own)
        }
        "help-show" | "help-hide" => {
            now(&app, |n| n.of(HELP).open = what == "help-show");
            sync(&app);
            Ok(())
        }
        // As in LabVIEW: a right click on an empty place brings the palette to the pointer, where it may reach beyond the window.
        "summon" => (|| {
            let (c, f) = (app.cursor_position()?, own.scale_factor()?);
            let (mut px, mut py) = (c.x / f + 2.0, c.y / f + 2.0);
            if let Ok(Some(m)) = app.monitor_from_point(c.x, c.y) {
                let (at, size): (LogicalPosition<f64>, LogicalSize<f64>) = (m.position().to_logical(m.scale_factor()), m.size().to_logical(m.scale_factor()));
                let high = own.outer_size().map(|s| s.to_logical::<f64>(f).height).unwrap_or(300.0);
                px = px.min(at.x + size.width - WIDTH - 4.0).max(at.x);
                py = py.min(at.y + size.height - high - 8.0).max(at.y);
            }
            let back = place(&own).map(|p| (p.x, p.y));
            now(&app, |n| {
                let w = n.of(&first(k));
                if w.summoned.is_none() { w.summoned = Some((w.open, back)); }
                w.open = true;
            });
            own.set_position(LogicalPosition::new(px, py))?;
            sync(&app);
            Ok(())
        })(),
        // Something was picked, or the click went elsewhere: back to where it was, or away.
        "dismiss" => {
            let Some((open, back)) = now(&app, |n| n.of(&first(k)).summoned.take()) else { return Ok(()) };
            now(&app, |n| {
                n.of(&first(k)).open = open;
                if !open { n.loose(k).iter().for_each(|l| n.of(l).open = false); }
            });
            sync(&app);
            match back { Some((x, y)) => own.set_position(LogicalPosition::new(x, y)), None => Ok(()) }
        }
        "front" => key(&app, &owner),
        "group" => {
            let t = tool.unwrap_or_default();
            group(&app, k, t["group"].as_str().unwrap_or(""), t["n"].as_u64().unwrap_or(0))
        }
        "pin" => {
            now(&app, |n| n.of(&label).pinned = x != 0.0);
            Ok(())
        }
        "shut" => {
            shut(&app, &label);
            Ok(())
        }
        "grab" => {
            now(&app, |n| { let w = n.of(&label); w.placed = true; w.pinned = true; w.lifted = None; });
            window.start_dragging()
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
            now(&app, |n| { let w = n.of(&label); w.placed = true; w.home = Some((x, y)); });
            window.set_position(LogicalPosition::new(x, y))
        }
        // As high as what is in it.
        "size" => if label == HELP { help_fits(&app, &window, y.clamp(40.0, 1000.0)) } else { grow_down(&window, y.clamp(60.0, 1000.0)) }.map(|_| {
            now(&app, |n| n.of(&label).ready = true);
            sync(&app)
        }),
        // A tool carried by the pointer over the owner's window.
        "drag" | "drop" => (|| {
            let (c, p, f) = (app.cursor_position()?, owner.outer_position()?, owner.scale_factor()?);
            let size: LogicalSize<f64> = owner.outer_size()?.to_logical(f);
            app.emit_to(owner.label(), "tools", json!({ "do": what, "tool": tool, "x": (c.x - p.x as f64) / f, "y": (c.y - p.y as f64) / f, "h": size.height }))?;
            if what == "drop" { key(&app, &owner) } else { Ok(()) }
        })(),
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())
}

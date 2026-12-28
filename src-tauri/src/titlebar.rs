//! Help, at the right of the title bar of each window of a program (macOS).
//! Pressing it does what Help Window of the View menu does, for that window.
#![cfg(target_os = "macos")]
use objc2::runtime::{AnyObject, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

static APP: OnceLock<AppHandle> = OnceLock::new();

extern "C-unwind" fn pressed(_this: &AnyObject, _cmd: Sel, sender: *mut AnyObject) {
    let Some(app) = APP.get() else { return };
    if sender.is_null() { return }
    let window: *mut AnyObject = unsafe { msg_send![sender, window] };
    for (label, w) in app.webview_windows() {
        if w.ns_window().is_ok_and(|p| p as *mut AnyObject == window) {
            let _ = app.emit_to(label.as_str(), "menu", "help");
        }
    }
}
/// The one object all the buttons tell.
fn target() -> *mut AnyObject {
    static T: OnceLock<usize> = OnceLock::new();
    *T.get_or_init(|| unsafe {
        let Some(mut b) = ClassBuilder::new(c"VIcraftHelpTarget", class!(NSObject)) else { return 0 };
        b.add_method(sel!(help:), pressed as extern "C-unwind" fn(_, _, _));
        let o: *mut AnyObject = msg_send![b.register(), new];
        o as usize
    }) as *mut AnyObject
}
unsafe fn text(s: &std::ffi::CStr) -> *mut AnyObject {
    unsafe { msg_send![class!(NSString), stringWithUTF8String: s.as_ptr()] }
}
/// Only from the main thread. A window that has it already is left alone.
pub fn add(w: &WebviewWindow) {
    let _ = APP.set(w.app_handle().clone());
    let (Ok(p), to) = (w.ns_window(), target()) else { return };
    let window = p as *mut AnyObject;
    if window.is_null() || to.is_null() { return }
    unsafe {
        let have: *mut AnyObject = msg_send![window, titlebarAccessoryViewControllers];
        let count: usize = if have.is_null() { 0 } else { msg_send![have, count] };
        if count > 0 { return }
        let image: *mut AnyObject = msg_send![class!(NSImage), imageWithSystemSymbolName: text(c"questionmark.circle"), accessibilityDescription: text(c"Help window")];
        if image.is_null() { return }
        let button: *mut AnyObject = msg_send![class!(NSButton), buttonWithImage: image, target: to, action: sel!(help:)];
        if button.is_null() { return }
        let _: () = msg_send![button, setBordered: false];
        let _: () = msg_send![button, setToolTip: text(c"Help window: tells what you point at")];
        let _: () = msg_send![button, sizeToFit];
        let holder: *mut AnyObject = msg_send![class!(NSTitlebarAccessoryViewController), new];
        let _: () = msg_send![holder, setView: button];
        // NSLayoutAttributeRight
        let _: () = msg_send![holder, setLayoutAttribute: 2isize];
        let _: () = msg_send![window, addTitlebarAccessoryViewController: holder];
    }
}

//! A picture of what a window shows, for an AI that wants to look.
use tauri::WebviewWindow;

#[cfg(not(target_os = "macos"))]
pub fn take(_: &WebviewWindow) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(target_os = "macos")]
pub fn take(w: &WebviewWindow) -> Result<Option<String>, String> {
    use block2::RcBlock;
    use objc2::{class, msg_send, runtime::AnyObject};
    let (to, from) = std::sync::mpsc::channel();
    w.with_webview(move |v| {
        let done = RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
            // The image is there until this returns; its bytes are copied.
            let png = unsafe {
                if image.is_null() {
                    None
                } else {
                    let tiff: *mut AnyObject = msg_send![image, TIFFRepresentation];
                    let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
                    let none: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
                    // 4: NSBitmapImageFileTypePNG.
                    let data: *mut AnyObject = if rep.is_null() { rep } else { msg_send![rep, representationUsingType: 4usize, properties: none] };
                    if data.is_null() {
                        None
                    } else {
                        let text: *mut AnyObject = msg_send![data, base64EncodedStringWithOptions: 0usize];
                        let c: *const std::ffi::c_char = msg_send![text, UTF8String];
                        (!c.is_null()).then(|| std::ffi::CStr::from_ptr(c).to_string_lossy().into_owned())
                    }
                }
            };
            let _ = to.send(png);
        });
        // On the window's own thread, with its own web view.
        unsafe {
            let view = v.inner() as *const AnyObject;
            let _: () = msg_send![view, takeSnapshotWithConfiguration: std::ptr::null::<AnyObject>(), completionHandler: &*done];
        }
    })
    .map_err(|e| e.to_string())?;
    from.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| "The window gave no picture.")?.map(Some).ok_or("The window gave no picture.".into())
}

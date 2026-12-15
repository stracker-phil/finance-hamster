//! Hamster's debug-build hooks beside Burrow's (`burrow_tauri::dev`: window placement, background launches,
//! running JavaScript; ADR 0023): painting while covered and pretended notification settings. Only compiled
//! into debug builds.

use objc2::runtime::{AnyObject, Bool, Sel};
use objc2::{msg_send, sel};

use crate::notify::Permission;

/// The prefix of the variables Burrow's dev hooks read (`HAMSTER_WINDOW_FRAME`, `HAMSTER_BACKGROUND`).
pub const PREFIX: &str = crate::window::MAIN_WINDOW.dev_prefix;

/// `HAMSTER_BACKGROUND=1` keeps the windows from taking focus.
pub fn background() -> bool {
    burrow_tauri::dev::background(PREFIX)
}

/// With `HAMSTER_BACKGROUND=1`, keeps the webview painting while other windows cover it, so
/// `scripts/dev/screenshot.sh` captures the page instead of a blank window.
pub fn keep_painting_when_covered(window: &tauri::WebviewWindow) {
    if !background() {
        return;
    }
    let result = window.with_webview(|webview| {
        // SAFETY: on macOS `inner` is the window's WKWebView.
        if let Some(view) = unsafe { webview.inner().cast::<AnyObject>().as_ref() } {
            disable_occlusion_detection(view);
        }
    });
    if let Err(e) = result {
        log::warn!("Couldn't keep the debug window painting: {e}");
    }
}

/// WebKit's private switch; sent only when the view answers to it.
fn disable_occlusion_detection(view: &AnyObject) {
    let selector: Sel = sel!(_setWindowOcclusionDetectionEnabled:);
    // SAFETY: both messages take and return plain values, and the second is sent only when the view answers to it.
    unsafe {
        let answers: bool = msg_send![view, respondsToSelector: selector];
        if answers {
            let _: () = msg_send![view, _setWindowOcclusionDetectionEnabled: Bool::NO];
        }
    }
}

/// `HAMSTER_NOTIFICATIONS=temporary|off|not_asked` pretends macOS set Hamster's notifications so; `system` asks
/// macOS for the debug app's real settings. Unset, they count as persistent, so the demo seed shows no warning.
pub fn notifications() -> Option<Permission> {
    match burrow_tauri::dev::var(PREFIX, "NOTIFICATIONS").as_deref() {
        Some("system") => None,
        Some("temporary") => Some(Permission::Temporary),
        Some("off") => Some(Permission::Off),
        Some("not_asked") => Some(Permission::NotAsked),
        _ => Some(Permission::Persistent),
    }
}

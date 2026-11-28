//! Debug-build conveniences for driving the app from scripts/dev without disturbing the owner: window
//! placement, background launches and running JavaScript (ADR 0023). Only compiled into debug builds.

use objc2::runtime::{AnyObject, Bool, Sel};
use objc2::{msg_send, sel};

use crate::notify::Permission;

/// `HAMSTER_WINDOW_FRAME="x,y,width,height"` (logical points) places the main window.
pub fn window_frame() -> Option<(f64, f64, f64, f64)> {
    parse_frame(&std::env::var("HAMSTER_WINDOW_FRAME").ok()?)
}

/// `HAMSTER_BACKGROUND=1` keeps the windows from taking focus.
pub fn background() -> bool {
    std::env::var("HAMSTER_BACKGROUND").is_ok_and(|v| v == "1")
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
    match std::env::var("HAMSTER_NOTIFICATIONS").as_deref() {
        Ok("system") => None,
        Ok("temporary") => Some(Permission::Temporary),
        Ok("off") => Some(Permission::Off),
        Ok("not_asked") => Some(Permission::NotAsked),
        _ => Some(Permission::Persistent),
    }
}

/// Runs JavaScript sent by `scripts/dev/js.sh` in the main window, or in another one named by a first line
/// `@<label>`.
pub fn eval(app: &tauri::AppHandle, js: &str) {
    use tauri::Manager;
    let (label, js) = match js.strip_prefix('@').and_then(|rest| rest.split_once('\n')) {
        Some((label, rest)) => (label.trim(), rest),
        None => (crate::window::MAIN, js),
    };
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    if let Err(e) = window.eval(js) {
        log::warn!("Couldn't evaluate script from scripts/dev: {e}");
    }
}

fn parse_frame(raw: &str) -> Option<(f64, f64, f64, f64)> {
    let v: Vec<f64> = raw
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    if !v.iter().all(|n| n.is_finite()) {
        return None;
    }
    match v[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 => Some((x, y, w, h)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frames_and_rejects_garbage() {
        assert_eq!(
            parse_frame("-3000, -537, 1400,900"),
            Some((-3000.0, -537.0, 1400.0, 900.0))
        );
        for raw in ["1,2,3", "1,2,0,4", "a,b,c,d", "1,2,3,4,5", ""] {
            assert_eq!(parse_frame(raw), None, "{raw}");
        }
    }

    #[test]
    fn non_finite_or_non_positive_sizes_are_rejected() {
        for raw in ["NaN,0,10,10", "0,0,inf,10", "0,0,-5,10", "0,0,10,0"] {
            assert_eq!(parse_frame(raw), None, "{raw}");
        }
    }

    #[test]
    fn whitespace_around_numbers_is_ignored() {
        assert_eq!(parse_frame("  1 , 2 ,  3,4 "), Some((1.0, 2.0, 3.0, 4.0)));
    }
}

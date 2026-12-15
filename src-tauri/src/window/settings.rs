//! The Settings window through Burrow's `SettingsWindow`: built on first use at `?page=<id>` and hidden on
//! close, so it reopens on the page it showed. Hamster adds the title that follows the UI language, the
//! `WINDOW_OPENED_EVENT` and bringing the window forward.

use burrow_tauri::settings_window::SettingsWindow;
use tauri::{AppHandle, Emitter, Manager};

use crate::events::{OPEN_SETTINGS_EVENT, WINDOW_OPENED_EVENT};

fn title() -> String {
    crate::tr!("Settings", "Einstellungen")
}

fn window() -> SettingsWindow {
    SettingsWindow::new(
        super::SETTINGS,
        title(),
        "src/windows/settings/index.html",
        OPEN_SETTINGS_EVENT,
    )
}

/// Follows a new language; the title shows in the Window menu and in Mission Control.
pub fn retitle(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(super::SETTINGS)
        && let Err(e) = window.set_title(&title())
    {
        log::warn!("Couldn't retitle Settings: {e}");
    }
}

/// Shows Settings at `page` when given (else where it was) and brings it forward; emits
/// `WINDOW_OPENED_EVENT` to it when it was hidden.
pub fn open(app: &AppHandle, page: Option<&str>) {
    #[cfg(debug_assertions)]
    let built = app.get_webview_window(super::SETTINGS).is_none();
    let Some(window) = window().prepare(app, page) else {
        return;
    };
    #[cfg(debug_assertions)]
    if built {
        crate::dev::keep_painting_when_covered(&window);
    }
    let opening = !window.is_visible().unwrap_or(true);
    if let Err(e) = window.show() {
        log::warn!("Couldn't show Settings: {e}");
    }
    if opening {
        crate::usage::record_window(app, super::SETTINGS, crate::usage::WindowAction::Open);
    }
    if opening && let Err(e) = window.emit_to(super::SETTINGS, WINDOW_OPENED_EVENT, ()) {
        log::warn!("Couldn't tell Settings it opened: {e}");
    }
    bring_to_front(&window);
}

/// Unminimizes and focuses Settings, unless a debug build runs in the background.
fn bring_to_front(window: &tauri::WebviewWindow) {
    #[cfg(debug_assertions)]
    if crate::dev::background() {
        return;
    }
    // Failing only means the window is gone; there is nothing left to bring forward.
    let _ = window.unminimize();
    let _ = window.set_focus();
}

//! The app's windows. Closing one hides it; the app keeps running until it quits (ADR 0035).

pub mod settings;

use burrow_tauri::window::MainWindow;
use tauri::AppHandle;

/// `HAMSTER_BACKGROUND=1` keeps the debug build's windows from taking focus, so scripts/dev never steal it.
pub const MAIN_WINDOW: MainWindow = MainWindow::new("HAMSTER");
pub const MAIN: &str = MAIN_WINDOW.label;
/// Closing Settings hides it, like the main window.
pub const SETTINGS: &str = "settings";

/// Shows the hidden or minimized main window and brings it to the front.
pub fn show_main(app: &AppHandle) {
    crate::app::check_day(app);
    MAIN_WINDOW.show(app);
}

/// Shows the main window without bringing the app to the front.
pub fn show_main_in_background(app: &AppHandle) {
    crate::app::check_day(app);
    if !main_visible(app) {
        crate::usage::record_window(app, MAIN, crate::usage::WindowAction::Open);
    }
    MAIN_WINDOW.show_in_background(app);
}

pub fn main_visible(app: &AppHandle) -> bool {
    MAIN_WINDOW.visible(app)
}

pub use burrow_tauri::window::hide;

/// Hides the main window or Settings on close and returns true, so the close doesn't proceed.
pub fn close_requested(app: &AppHandle, label: &str) -> bool {
    let ours = label == MAIN || label == SETTINGS;
    if ours {
        crate::usage::record_window(app, label, crate::usage::WindowAction::Close);
        hide(app, label);
    }
    ours
}

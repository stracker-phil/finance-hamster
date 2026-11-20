use tauri::{AppHandle, State};

use super::{Here, HereLink, Place};

/// The window says which page it shows, so a link can name it.
#[tauri::command]
pub fn link_here(here: State<'_, Here>, place: Place, filter: String, title: String) {
    here.set(place, filter, title);
}

/// The page shown as a link; None before the window said where it is.
#[tauri::command]
pub fn link_current(app: AppHandle) -> Option<HereLink> {
    super::here(&app)
}

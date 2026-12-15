//! The usage log (catalog `usage-log`, ADR 0123) on Burrow's writer: one JSON line per thing the owner did, in
//! `<log dir>/usage/usage-YYYY-MM.jsonl`. Lines carry ids, kinds and counts only, never a name, an amount or a
//! file.

pub use burrow_core::usage::{LaunchHow, UsageEvent, Via, WindowAction};
use burrow_core::usage::{UsageLog, UsageSource};
pub use burrow_tauri::usage::{close, record};
use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, AppResult};

const SOURCE: UsageSource = UsageSource {
    app: "hamster",
    build: env!("CARGO_PKG_VERSION"),
};

/// Starts the log, recording while `enabled` (Settings → Privacy & Data).
pub fn manage(app: &AppHandle, enabled: bool) {
    burrow_tauri::usage::manage(app, SOURCE, enabled);
}

/// Starts or stops recording at once.
pub fn set_enabled(app: &AppHandle, on: bool) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.set_enabled(on);
    }
}

/// A command the owner ran, and from where.
pub fn record_command(app: &AppHandle, id: &str, via: Via) {
    record(
        app,
        UsageEvent::Command {
            id: id.to_string(),
            via,
        },
    );
}

/// A window opening, coming to the front or closing.
pub fn record_window(app: &AppHandle, label: &str, action: WindowAction) {
    record(
        app,
        UsageEvent::Window {
            name: label.to_string(),
            action,
        },
    );
}

/// What the page saw the owner do: views, overlays, page commands and error kinds.
#[tauri::command]
pub fn usage_record(log: State<'_, UsageLog>, event: UsageEvent) {
    log.record_from_page(event);
}

/// Help → Show Usage Log: the log's folder in Finder.
pub fn show_folder(app: &AppHandle) -> AppResult<()> {
    let log = app.try_state::<UsageLog>().ok_or_else(|| {
        AppError::Internal(crate::tr!(
            "The usage log has no folder",
            "Das Nutzungsprotokoll hat keinen Ordner"
        ))
    })?;
    let dir = log.dir();
    burrow_core::fs::create_private_dir(dir)?;
    tauri_plugin_opener::open_path(dir, None::<&str>).map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't open the usage log folder: {e}",
            "Der Ordner des Nutzungsprotokolls konnte nicht geöffnet werden: {e}"
        ))
    })
}

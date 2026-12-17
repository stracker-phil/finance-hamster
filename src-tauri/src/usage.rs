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

/// How a link is recorded: it navigates and runs no command.
pub const LINK_OPEN: &str = "link:open";
/// The prefix of a CLI request that names no command (`cli:<kind>`).
pub const CLI_REQUEST: &str = "cli:";

/// Starts the log, recording while `enabled` (Settings → Privacy & Data).
pub fn manage(app: &AppHandle, enabled: bool) {
    burrow_tauri::usage::manage(app, SOURCE, enabled);
    burrow_tauri::usage::name_commands_by(app, command_name);
}

/// A command by the id the bus registered it under; a CLI request without a command and a link keep their
/// own id. Any other id is not recorded.
pub fn command_name(id: &str) -> Option<String> {
    if id == LINK_OPEN || id.starts_with(CLI_REQUEST) {
        return Some(id.to_string());
    }
    crate::commands::bus().registered_id(id).map(Into::into)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_command_id_is_recorded_under_its_own_name() {
        assert_eq!(
            command_name("go:documents"),
            Some("go:documents".to_string())
        );
    }

    #[test]
    fn an_id_the_bus_does_not_know_is_not_recorded() {
        assert_eq!(command_name("demo:unknown"), None);
    }

    #[test]
    fn a_link_is_recorded_under_its_own_id() {
        assert_eq!(command_name(LINK_OPEN), Some(LINK_OPEN.to_string()));
    }

    #[test]
    fn a_cli_request_without_a_command_is_recorded_under_its_own_id() {
        let id = format!("{CLI_REQUEST}Status");
        assert_eq!(command_name(&id), Some(id));
    }
}

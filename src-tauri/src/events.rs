//! Every event the backend emits to the page, with its payload type.

/// Payload: `launch::LaunchEvent`, held until the page calls `launch_listen`.
pub const LAUNCH_EVENT: &str = "launch";
/// No payload; a hidden window was shown again (the main window tells every window, Settings only itself).
pub const WINDOW_OPENED_EVENT: &str = "window_opened";
/// No payload; the local date changed while the app ran, so every view that counts days is stale.
pub const DAY_CHANGED_EVENT: &str = "day_changed";
/// Payload: the command id; the main window carries out a page command (`commands::run`).
pub const RUN_COMMAND_EVENT: &str = "run_command";
/// Payload: the Settings page or row id to show.
pub const OPEN_SETTINGS_EVENT: &str = "open_settings";
/// Payload: `db::commands::DataChanged`, the tables a write touched.
pub const DATA_CHANGED_EVENT: &str = "data_changed";
/// No payload; `settings.json` changed and every window reads it again.
pub const SETTINGS_CHANGED_EVENT: &str = "settings_changed";

/// A dropped statement was read (or refused); payload `ImportReady`.
pub const IMPORT_READY_EVENT: &str = "import_ready";
/// A dropped invoice PDF was read (or refused); payload `AddReady`.
pub const ADD_READY_EVENT: &str = "add_ready";
/// Payload: whether the files dragged over the main window could be dropped there (a PDF among them); false
/// once they leave or are dropped.
pub const DROP_HOVER_EVENT: &str = "drop_hover";
/// No payload; a check of the stored PDFs finished (`integrity::LastCheck`).
pub const FILES_CHECKED: &str = "files_checked";
/// No payload; newer ECB rates arrived (`rates::refresh`), so a document showing a rate is stale.
pub const RATES_CHANGED: &str = "rates_changed";
/// No payload; what macOS allows Hamster's notifications changed (`notify::Permission`).
pub const NOTIFICATIONS_CHANGED: &str = "notifications_changed";
/// No payload; a shortcut changed (`commands::keys`).
pub const COMMANDS_CHANGED: &str = "commands_changed";
/// No payload; a profile was renamed (`profiles.json`).
pub const PROFILES_CHANGED: &str = "profiles_changed";
/// No payload; the app opened another profile, and every view of the old one is stale (ADR 0061).
pub const PROFILE_SWITCHED: &str = "profile_switched";

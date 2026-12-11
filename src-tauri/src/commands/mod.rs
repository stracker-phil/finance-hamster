//! The command bus (ADR 0046): every action the menus, the palette, shortcuts and the CLI run, by id, on
//! Burrow's `CommandBus` with Hamster's `Text` as the title type, so a missing translation does not compile.
//! Rust runs the app-wide commands; the rest are page commands, sent to the main window to carry out.

use std::sync::LazyLock;

use burrow_core::bus::{self, Spec};
use burrow_core::keybindings::KeyDefaults;
use burrow_core::keys::binding_label;
use burrow_core::log_text::sanitize_log_text;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::events::RUN_COMMAND_EVENT;
use crate::i18n::Text;
use crate::window;

pub mod handlers;
pub mod keys;

pub type Bus = bus::CommandBus<AppHandle, AppError, Text>;
type Registration = bus::Command<AppHandle, AppError, Text>;

/// A command's default shortcut in Burrow's stored form (`Mod+Shift+K`), attached to its registration.
struct DefaultKey(Option<&'static str>);

/// The main window shows itself, then handles the id.
fn page(id: &'static str, title: Text, key: Option<&'static str>) -> Registration {
    Spec::new(id, title)
        .with(DefaultKey(key))
        .run(move |app: AppHandle| async move { send_to_page(&app, id) })
}

/// Work that may touch files, on the blocking pool, with the window left as it is.
fn in_rust(id: &'static str, title: Text, work: fn(&AppHandle) -> AppResult<()>) -> Registration {
    Spec::new(id, title)
        .with(DefaultKey(None))
        .run(move |app: AppHandle| async move {
            tauri::async_runtime::spawn_blocking(move || work(&app))
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?
        })
}

fn send_to_page(app: &AppHandle, id: &str) -> AppResult<()> {
    window::show_main(app);
    app.emit_to(window::MAIN, RUN_COMMAND_EVENT, id)
        .map_err(|e| {
            AppError::Internal(crate::tr!(
                "Couldn't send {id} to the window: {e}",
                "{id} ließ sich nicht ans Fenster senden: {e}"
            ))
        })
}

fn registrations() -> Vec<Registration> {
    vec![
        page("edit:undo", Text::new("Undo", "Widerrufen"), Some("Mod+Z")),
        page(
            "edit:redo",
            Text::new("Redo", "Wiederholen"),
            Some("Mod+Shift+Z"),
        ),
        page(
            "edit:copy-link",
            Text::new("Copy Link to This Page", "Link zu dieser Seite kopieren"),
            Some("Mod+Alt+C"),
        ),
        page("go:today", Text::new("Today", "Heute"), Some("Mod+1")),
        page(
            "go:subscriptions",
            Text::new("Subscriptions", "Abos"),
            Some("Mod+2"),
        ),
        page(
            "go:statements",
            Text::new("Accounts", "Konten"),
            Some("Mod+3"),
        ),
        page(
            "go:documents",
            Text::new("Documents", "Dokumente"),
            Some("Mod+4"),
        ),
        page(
            "go:review",
            Text::new("Review Lines", "Buchungen prüfen"),
            None,
        ),
        page(
            "go:year:newest",
            Text::new("Newest Tax Year", "Neuestes Steuerjahr"),
            Some("Mod+5"),
        ),
        page(
            "go:year:second",
            Text::new("Second Newest Tax Year", "Zweitneuestes Steuerjahr"),
            Some("Mod+6"),
        ),
        page(
            "go:year:third",
            Text::new("Third Newest Tax Year", "Drittneuestes Steuerjahr"),
            Some("Mod+7"),
        ),
        page(
            "go:year:fourth",
            Text::new("Fourth Newest Tax Year", "Viertneuestes Steuerjahr"),
            Some("Mod+8"),
        ),
        page(
            "go:year:fifth",
            Text::new("Fifth Newest Tax Year", "Fünftneuestes Steuerjahr"),
            Some("Mod+9"),
        ),
        page("go:back", Text::new("Back", "Zurück"), Some("Mod+[")),
        page(
            "go:forward",
            Text::new("Forward", "Vorwärts"),
            Some("Mod+]"),
        ),
        page(
            "palette:open",
            Text::new("Command Palette…", "Befehlspalette …"),
            Some("Mod+K"),
        ),
        page(
            "statement:import",
            Text::new("Import Statement…", "Kontoauszug importieren …"),
            Some("Mod+I"),
        ),
        page(
            "document:add",
            Text::new("Add Invoice…", "Beleg hinzufügen …"),
            Some("Mod+O"),
        ),
        page(
            "payslip:add",
            Text::new("Add Payslip…", "Lohnzettel hinzufügen …"),
            None,
        ),
        page(
            "other:add",
            Text::new("Add Other Document…", "Anderes Dokument hinzufügen …"),
            None,
        ),
        page(
            "year:export",
            Text::new("Export Tax Year…", "Steuerjahr exportieren …"),
            Some("Mod+E"),
        ),
        page(
            "year:categories",
            Text::new("Choose Categories…", "Kategorien wählen …"),
            None,
        ),
        page(
            "year:ruleset",
            Text::new("Tax Rules…", "Steuerregeln …"),
            None,
        ),
        page(
            "year:log",
            Text::new("Show Tax Year Log", "Protokoll des Steuerjahrs anzeigen"),
            None,
        ),
        page(
            "year:archive",
            Text::new("Show Tax Year Archive", "Archiv des Steuerjahrs anzeigen"),
            None,
        ),
        page(
            "year:snapshot",
            Text::new("Open Snapshot PDF", "Schnappschuss-PDF öffnen"),
            None,
        ),
        page(
            "year:close",
            Text::new("Close Tax Year…", "Steuerjahr abschließen …"),
            None,
        ),
        page(
            "year:reopen",
            Text::new("Reopen Tax Year…", "Steuerjahr wieder öffnen …"),
            None,
        ),
        page(
            "subscription:new",
            Text::new("New Subscription", "Neues Abo"),
            Some("Mod+N"),
        ),
        page(
            "filter:focus",
            Text::new("Filter This Page", "Diese Seite filtern"),
            Some("Mod+F"),
        ),
        page(
            "view:payslips",
            Text::new("Show or Hide Payslips", "Lohnzettel ein- oder ausblenden"),
            Some("Mod+Alt+L"),
        ),
        Spec::new("app:settings", Text::new("Settings…", "Einstellungen …"))
            .with(DefaultKey(Some("Mod+,")))
            .run_now(|app: &AppHandle| window::settings::open(app, None)),
        in_rust(
            "app:logs",
            Text::new("Open Log Folder", "Log-Ordner öffnen"),
            handlers::open_log_folder,
        ),
        in_rust(
            "app:data",
            Text::new("Show Data Folder", "Datenordner anzeigen"),
            handlers::show_data_folder,
        ),
    ]
}

static BUS: LazyLock<Bus> = LazyLock::new(|| {
    let mut bus = Bus::new(|_, id, error: &AppError| {
        log::warn!(
            "Command {} failed: {:?}",
            sanitize_log_text(id),
            error.kind()
        );
    });
    for command in registrations() {
        bus.add(command);
    }
    bus
});

/// Every command, registered once.
pub fn bus() -> &'static Bus {
    &BUS
}

static DEFAULTS: LazyLock<KeyDefaults> = LazyLock::new(|| {
    KeyDefaults::new(bus().infos().map(|(id, info)| {
        let key = info.meta::<DefaultKey>().and_then(|key| key.0);
        (id, key)
    }))
});

/// Each command's default shortcut, every command listed.
pub fn defaults() -> &'static KeyDefaults {
    &DEFAULTS
}

pub fn title(id: &str) -> Option<Text> {
    bus().info(id).map(|info| info.title)
}

/// A command as the palette and the Shortcuts page list it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct CommandInfo {
    pub id: String,
    pub title: String,
    /// The shortcut as macOS draws it (`⇧⌘K`).
    pub shortcut: Option<String>,
    /// The owner changed this command's shortcut.
    pub custom: bool,
}

/// Every command with its shortcut, the owner's own ones in `keys` applied.
pub fn list_with(keys: &keys::Keybindings) -> Vec<CommandInfo> {
    bus()
        .infos()
        .map(|(id, info)| CommandInfo {
            id: id.to_string(),
            title: info.title.get().to_string(),
            shortcut: keys.effective(id).map(|binding| binding_label(&binding)),
            custom: keys.is_custom(id),
        })
        .collect()
}

/// Every command with the owner's shortcuts.
pub fn list() -> Vec<CommandInfo> {
    list_with(keys::keybindings())
}

/// Runs a command for a caller that shows its failure (the page, the CLI).
pub async fn run(app: AppHandle, id: &str) -> AppResult<()> {
    bus().run_or_err(app, id).await
}

/// Runs a command without waiting (menu items); a failure is logged.
pub fn spawn(app: &AppHandle, id: &str) {
    let app = app.clone();
    let id = id.to_string();
    tauri::async_runtime::spawn(async move { bus().run(app, &id).await });
}

#[cfg(test)]
mod tests;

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

/// The main window shows itself, then handles the id.
fn page(id: &'static str, title: Text) -> Registration {
    Spec::new(id, title).run(move |app: AppHandle| async move { send_to_page(&app, id) })
}

/// Work that may touch files, on the blocking pool, with the window left as it is.
fn in_rust(id: &'static str, title: Text, work: fn(&AppHandle) -> AppResult<()>) -> Registration {
    Spec::new(id, title).run(move |app: AppHandle| async move {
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
        page("edit:undo", Text::new("Undo", "Widerrufen")),
        page("edit:redo", Text::new("Redo", "Wiederholen")),
        page(
            "edit:copy-link",
            Text::new("Copy Link to This Page", "Link zu dieser Seite kopieren"),
        ),
        page("go:today", Text::new("Today", "Heute")),
        page("go:subscriptions", Text::new("Subscriptions", "Abos")),
        page("go:statements", Text::new("Accounts", "Konten")),
        page("go:documents", Text::new("Documents", "Dokumente")),
        page("go:review", Text::new("Review Lines", "Buchungen prüfen")),
        page(
            "go:year:newest",
            Text::new("Newest Tax Year", "Neuestes Steuerjahr"),
        ),
        page(
            "go:year:second",
            Text::new("Second Newest Tax Year", "Zweitneuestes Steuerjahr"),
        ),
        page(
            "go:year:third",
            Text::new("Third Newest Tax Year", "Drittneuestes Steuerjahr"),
        ),
        page(
            "go:year:fourth",
            Text::new("Fourth Newest Tax Year", "Viertneuestes Steuerjahr"),
        ),
        page(
            "go:year:fifth",
            Text::new("Fifth Newest Tax Year", "Fünftneuestes Steuerjahr"),
        ),
        page("go:back", Text::new("Back", "Zurück")),
        page("go:forward", Text::new("Forward", "Vorwärts")),
        page(
            "palette:open",
            Text::new("Command Palette…", "Befehlspalette …"),
        ),
        page(
            "statement:import",
            Text::new("Import Statement…", "Kontoauszug importieren …"),
        ),
        page(
            "document:add",
            Text::new("Add Invoice…", "Beleg hinzufügen …"),
        ),
        page(
            "payslip:add",
            Text::new("Add Payslip…", "Lohnzettel hinzufügen …"),
        ),
        page(
            "other:add",
            Text::new("Add Other Document…", "Anderes Dokument hinzufügen …"),
        ),
        page(
            "year:export",
            Text::new("Export Tax Year…", "Steuerjahr exportieren …"),
        ),
        page(
            "year:categories",
            Text::new("Choose Categories…", "Kategorien wählen …"),
        ),
        page("year:ruleset", Text::new("Tax Rules…", "Steuerregeln …")),
        page(
            "year:log",
            Text::new("Show Tax Year Log", "Protokoll des Steuerjahrs anzeigen"),
        ),
        page(
            "year:archive",
            Text::new("Show Tax Year Archive", "Archiv des Steuerjahrs anzeigen"),
        ),
        page(
            "year:snapshot",
            Text::new("Open Snapshot PDF", "Schnappschuss-PDF öffnen"),
        ),
        page(
            "year:close",
            Text::new("Close Tax Year…", "Steuerjahr abschließen …"),
        ),
        page(
            "year:reopen",
            Text::new("Reopen Tax Year…", "Steuerjahr wieder öffnen …"),
        ),
        page(
            "subscription:new",
            Text::new("New Subscription", "Neues Abo"),
        ),
        page(
            "filter:focus",
            Text::new("Filter This Page", "Diese Seite filtern"),
        ),
        page(
            "view:payslips",
            Text::new("Show or Hide Payslips", "Lohnzettel ein- oder ausblenden"),
        ),
        Spec::new("app:settings", Text::new("Settings…", "Einstellungen …"))
            .run_now(|app: &AppHandle| window::settings::open(app, None)),
        in_rust(
            "app:logs",
            Text::new("Open Log Folder", "Log-Ordner öffnen"),
            handlers::open_log_folder,
        ),
        in_rust(
            "app:usage-log",
            Text::new("Show Usage Log", "Nutzungsprotokoll anzeigen"),
            crate::usage::show_folder,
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

static DEFAULTS: LazyLock<KeyDefaults> = LazyLock::new(crate::menu::default_keys);

/// Each menu command's default shortcut, every menu command listed.
pub fn defaults() -> &'static KeyDefaults {
    &DEFAULTS
}

pub fn title(id: &str) -> Option<Text> {
    bus().info(id).map(|info| info.title)
}

/// A command as the palette and the Shortcuts page list it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct CommandInfo {
    pub id: String,
    pub title: String,
    /// The shortcut as macOS draws it (`⇧⌘K`).
    pub shortcut: Option<String>,
    /// The shortcut in stored form (`Mod+Shift+K`), the owner's own if they changed it.
    pub binding: Option<String>,
    /// The menu item's own shortcut in stored form.
    pub default_binding: Option<String>,
}

/// Every command with its shortcut, the owner's own ones in `keys` applied.
pub fn list_with(keys: &keys::Keybindings) -> Vec<CommandInfo> {
    bus()
        .infos()
        .map(|(id, info)| {
            let binding = keys.effective(id);
            CommandInfo {
                id: id.to_string(),
                title: info.title.get().to_string(),
                shortcut: binding.as_deref().map(binding_label),
                binding,
                default_binding: defaults().of(id).map(str::to_string),
            }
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

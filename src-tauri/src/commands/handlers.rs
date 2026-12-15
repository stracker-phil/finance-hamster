//! The bus as Tauri commands: the palette lists and runs commands.

use tauri::{AppHandle, Emitter, Manager};

use super::CommandInfo;
use super::keys::{Keybindings, keybindings};
use crate::error::{AppError, AppResult};
use crate::usage::Via;

/// The commands for the palette and the Shortcuts page; the first call reads the keybindings file.
#[tauri::command]
pub async fn list_commands() -> Vec<CommandInfo> {
    super::list()
}

#[tauri::command]
pub async fn run_command(app: AppHandle, id: String, via: Via) -> AppResult<()> {
    crate::usage::record_command(&app, &id, via);
    super::run(app, &id).await
}

/// Runs a change to the shortcuts on the blocking pool, then lets the menu bar and every window follow.
async fn edit_keys(
    app: AppHandle,
    edit: impl FnOnce(&Keybindings) -> AppResult<()> + Send + 'static,
) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || edit(keybindings()))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    crate::menu::refresh(&app);
    let _ = app.emit(crate::events::COMMANDS_CHANGED, ());
    Ok(())
}

/// Gives a command its own shortcut (null: none); the menu bar and every window follow.
#[tauri::command]
pub async fn keybinding_set(
    app: AppHandle,
    id: String,
    accelerator: Option<String>,
) -> AppResult<()> {
    edit_keys(app, move |keys| keys.set(&id, accelerator.as_deref())).await
}

/// Refuses a shortcut the command can never have (no ⌘, ⌃ or ⌥; not on a menu item).
#[tauri::command]
pub async fn keybinding_check(id: String, accelerator: String) -> AppResult<()> {
    keybindings().check(&id, &accelerator)
}

/// Rests the menu bar's keys while Settings records a shortcut, so every key press reaches the page.
#[tauri::command]
pub async fn menu_keys_pause(app: AppHandle, paused: bool) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || crate::menu::pause_keys(&app, paused))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// Moves a shortcut from the command holding it to this one.
#[tauri::command]
pub async fn keybinding_reassign(app: AppHandle, id: String, accelerator: String) -> AppResult<()> {
    edit_keys(app, move |keys| keys.reassign(&id, &accelerator)).await
}

/// Back to the command's default shortcut.
#[tauri::command]
pub async fn keybinding_reset(app: AppHandle, id: String) -> AppResult<()> {
    edit_keys(app, move |keys| keys.reset(&id)).await
}

/// Help → Show Data Folder: the folder holding the database, the journal and every PDF, in Finder.
pub fn show_data_folder(_app: &AppHandle) -> AppResult<()> {
    tauri_plugin_opener::reveal_item_in_dir(crate::config_dir()).map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't show the data folder: {e}",
            "Der Datenordner konnte nicht angezeigt werden: {e}"
        ))
    })
}

/// Help → Open Log Folder.
pub fn open_log_folder(app: &AppHandle) -> AppResult<()> {
    let dir = app.path().app_log_dir().map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't find the log folder: {e}",
            "Der Log-Ordner wurde nicht gefunden: {e}"
        ))
    })?;
    burrow_core::fs::create_private_dir(&dir)?;
    tauri_plugin_opener::open_path(&dir, None::<&str>).map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't open the log folder: {e}",
            "Der Log-Ordner konnte nicht geöffnet werden: {e}"
        ))
    })
}

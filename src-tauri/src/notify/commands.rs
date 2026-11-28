//! Reading and fixing what macOS allows Hamster's notifications (ADR 0093).

use tauri::{AppHandle, Emitter, Manager, State};

use super::Permission;
use crate::error::{AppError, AppResult};
use crate::platform::notifications as native;
use crate::state::AppState;

/// The release build always asks macOS; the debug build only with `HAMSTER_NOTIFICATIONS=system` (ADR 0022).
fn read() -> Permission {
    #[cfg(debug_assertions)]
    if let Some(pretended) = crate::dev::notifications() {
        return pretended;
    }
    native::read()
}

/// Asks macOS again and tells the windows when the answer changed. Blocks until macOS answers, so never on the
/// main thread.
pub fn refresh(app: &AppHandle) {
    let permission = read();
    if app.state::<AppState>().notifier.set_permission(permission) {
        log::info!("Notifications: {permission:?}");
        if let Err(e) = app.emit(crate::events::NOTIFICATIONS_CHANGED, ()) {
            log::warn!("Couldn't tell the windows the notification settings changed: {e}");
        }
    }
}

pub fn refresh_later(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || refresh(&app));
}

fn kept(app: &AppHandle) -> Permission {
    app.state::<AppState>().notifier.permission()
}

#[tauri::command]
pub fn notification_permission(state: State<'_, AppState>) -> Permission {
    state.notifier.permission()
}

/// Shows macOS's question when it never asked, then opens Hamster's page in System Settings unless that
/// already made them persistent.
#[tauri::command]
pub async fn fix_notifications(app: AppHandle) -> AppResult<()> {
    if kept(&app) == Permission::NotAsked {
        let asked = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            native::ask();
            refresh(&asked);
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    // Allowed after the question is usually Temporary, macOS's default.
    if kept(&app) == Permission::Persistent {
        return Ok(());
    }
    let url = native::settings_url(&app.config().identifier);
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't open System Settings: {e}",
            "Die Systemeinstellungen konnten nicht geöffnet werden: {e}"
        ))
    })
}

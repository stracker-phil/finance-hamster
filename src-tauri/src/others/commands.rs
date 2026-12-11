//! Other documents as Tauri commands.

use tauri::{AppHandle, State};

use super::edit::{self, OtherEdit};
use super::view::{self, OtherGroup, OtherView};
use crate::date::DateOrder;
use crate::db::Written;
use crate::db::commands::announce;
use crate::error::{AppError, AppResult};
use crate::payslips::commands::PayslipAdded as Added;
use crate::state::AppState;
use crate::tr;

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn announced(app: &AppHandle, written: Written) -> String {
    announce(app, &written);
    written.label
}

/// Moves the files after a write and announces it.
pub fn relocate(app: &AppHandle, state: &AppState) {
    let db = state.db();
    match super::files::relocate(&db, db.dir()) {
        Ok(Some(written)) => announce(app, &written),
        Ok(None) => {}
        Err(e) => log::warn!("Couldn't move other document files: {:?}", e.kind()),
    }
}

#[tauri::command]
pub async fn others_list(state: State<'_, AppState>, query: String) -> AppResult<Vec<OtherGroup>> {
    view::list(&state.db(), &query, DateOrder::system())
}

#[tauri::command]
pub async fn other_view(state: State<'_, AppState>, id: String) -> AppResult<OtherView> {
    view::view(&state.db(), &id)
}

/// Keeps a PDF waiting in the Add sheet as an other document.
#[tauri::command]
pub async fn other_add_waiting(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> AppResult<Added> {
    let pending = state.adds.get(&token).ok_or_else(|| {
        AppError::NotFound(tr!(
            "This PDF is no longer waiting to be added",
            "Dieses PDF wartet nicht mehr aufs Hinzufügen"
        ))
    })?;
    let db = state.db();
    let (written, id) = edit::add(&db, db.dir(), &pending.original_name, &pending.bytes, now())?;
    state.adds.take(&token);
    Ok(Added {
        id,
        label: announced(&app, written),
    })
}

#[tauri::command]
pub async fn other_edit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    change: OtherEdit,
) -> AppResult<Option<String>> {
    let label = edit::edit(&state.db(), &id, &change)?.map(|w| announced(&app, w));
    relocate(&app, &state);
    Ok(label)
}

#[tauri::command]
pub async fn other_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<String> {
    let written = edit::delete(&state.db(), &id)?;
    Ok(announced(&app, written))
}

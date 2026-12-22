//! A document's history, the year log, the archive and the deletion log as Tauri commands.

use tauri::State;

use super::commands::now;
use super::history::{self, HistoryEntry};
use super::lifecycle::{self, ArchivedDocument, DeletionView};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub async fn document_history(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Vec<HistoryEntry>> {
    history::document_history(
        &state.db(),
        &id,
        state.settings.get().number_format(),
        crate::date::system_order(),
    )
}

#[tauri::command]
pub async fn year_log(
    state: State<'_, AppState>,
    year: i32,
    query: String,
) -> AppResult<Vec<HistoryEntry>> {
    history::year_log(
        &state.db(),
        year,
        &query,
        state.settings.get().number_format(),
        crate::date::system_order(),
    )
}

#[tauri::command]
pub async fn archive_list(
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<Vec<ArchivedDocument>> {
    lifecycle::archive(
        &state.db(),
        year,
        state.settings.get().archive_days,
        now(),
        crate::date::system_order(),
    )
}

#[tauri::command]
pub async fn deletion_log(state: State<'_, AppState>) -> AppResult<Vec<DeletionView>> {
    lifecycle::deletion_log(&state.db(), crate::date::system_order())
}

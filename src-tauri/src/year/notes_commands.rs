//! The tax year page's Notes view (ADR 0100).

use serde::Serialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use super::{close, year_notes};
use crate::db::Source;
use crate::db::commands::announce;
use crate::error::AppResult;
use crate::state::AppState;
use crate::taxyears::{self, YearState};

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct YearNotes {
    /// Markdown; empty when there are none.
    pub text: String,
    /// The year is closed; its notes are read-only.
    pub closed: bool,
    /// A closed year whose snapshot kept its notes as a PDF.
    pub archived: bool,
}

#[tauri::command]
pub async fn year_notes(state: State<'_, AppState>, year: i32) -> AppResult<YearNotes> {
    let db = state.db();
    let closed = db
        .read(|c| taxyears::row(c, year))?
        .is_some_and(|row| row.state == YearState::Closed);
    let archived = closed && close::snapshot_notes(&db, db.dir(), year)?.is_some();
    Ok(YearNotes {
        text: year_notes::text(&db, year)?,
        closed,
        archived,
    })
}

/// Keeps the year's notes; the label of the change, or null when nothing changed. A closed year refuses.
#[tauri::command]
pub async fn year_notes_save(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    text: String,
) -> AppResult<Option<String>> {
    let written = year_notes::save(
        &state.db(),
        year,
        &text,
        chrono::Utc::now().timestamp_millis(),
        Source::Ui,
    )?;
    if let Some(written) = &written {
        announce(&app, written);
    }
    Ok(written.map(|w| w.label))
}

//! Adding documents as Tauri commands; dropped invoice PDFs arrive through `offer`.

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use ts_rs::TS;

use super::add::{self, AddInput, AddPreview};
use super::amounts::{self, Estimate};
use super::commands::{now, relocate};
use crate::date::DateOrder;
use crate::db::Source;
use crate::db::commands::announce;
use crate::error::{AppError, AppResult};
use crate::events::ADD_READY_EVENT;
use crate::rules;
use crate::state::AppState;
use crate::statements::store as statements;
use crate::store::picked;
use crate::tr;

/// Reads the file, keeps it under a token and describes it for the Add document sheet.
fn read(app: &AppHandle, path: &Path) -> AppResult<AddPreview> {
    let state = app.state::<AppState>();
    let bytes = picked::read(path, picked::MAX_PDF_BYTES)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document.pdf".into());
    let db = state.db();
    let pending = add::prepare(&db, bytes, name)?;
    let token = state.queue_add(&db, pending.clone())?;
    add::preview(
        &db,
        token,
        &pending,
        state.settings.get().number_format(),
        DateOrder::system(),
    )
}

/// Asks for a PDF and reads it for the Add sheet; null when the panel was cancelled. Opened for bank line
/// `line_id` or item `item_key`, the sheet starts on them (`add::preset`).
#[tauri::command]
pub async fn document_add_choose(
    app: AppHandle,
    line_id: Option<String>,
    item_key: Option<String>,
) -> AppResult<Option<AddPreview>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(tr!("Add an Invoice PDF", "Rechnungs-PDF hinzufügen"))
        .add_filter(tr!("Invoice PDF", "Rechnungs-PDF"), &["pdf"])
        .pick_file(move |path| {
            let _ = tx.send(path);
        });
    let chosen = rx.await.map_err(|_| {
        AppError::Io(tr!(
            "The file panel closed without an answer",
            "Das Dateifenster wurde ohne Antwort geschlossen"
        ))
    })?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| {
        AppError::Io(tr!(
            "The chosen file isn't a file path: {e}",
            "Die gewählte Datei ist kein Dateipfad: {e}"
        ))
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        let preview = read(&app, &path)?;
        let line = match line_id {
            Some(id) => {
                let state = app.state::<AppState>();
                super::payments::choice_of(
                    &state.db(),
                    &id,
                    state.settings.get().number_format(),
                    DateOrder::system(),
                )?
            }
            None => None,
        };
        Ok(add::preset(preview, line, item_key))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
    .map(Some)
}

/// Adds a read document as a draft; returns the label of the change.
#[tauri::command]
pub async fn document_add_commit(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AddInput,
) -> AppResult<crate::payslips::commands::PayslipAdded> {
    let pending = state.adds.get(&input.token).ok_or_else(|| {
        AppError::NotFound(tr!(
            "This document is no longer waiting to be added",
            "Dieser Beleg wartet nicht mehr aufs Hinzufügen"
        ))
    })?;
    let db = state.db();
    let (written, id) = add::commit_new(&db, db.dir(), pending, &input, now(), Source::Ui)?;
    state.adds.take(&input.token);
    announce(&app, &written);
    relocate(&app, &state);
    Ok(crate::payslips::commands::PayslipAdded {
        id,
        label: written.label,
    })
}

#[tauri::command]
pub fn document_add_cancel(state: State<'_, AppState>, token: String) {
    state.adds.take(&token);
}

/// What a bank line counts as with an item, for the Add sheet; null without a line.
#[tauri::command]
pub async fn document_estimate(
    state: State<'_, AppState>,
    line_id: Option<String>,
    item_key: Option<String>,
) -> AppResult<Option<Estimate>> {
    let Some(id) = line_id else {
        return Ok(None);
    };
    let Some(line) = state.db().read(|c| statements::transaction_by_id(c, &id))? else {
        return Ok(None);
    };
    let ruleset = rules::ruleset(&state.db())?;
    let share = amounts::default_work_share(ruleset.as_ref(), item_key.as_deref());
    Ok(Some(amounts::estimate(
        ruleset.as_ref(),
        line.outflow_cents(),
        item_key.as_deref(),
        share,
        state.settings.get().number_format(),
    )))
}

/// Payload of `add_ready`: a dropped invoice read and waiting, or why it can't be added.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct AddReady {
    pub preview: Option<AddPreview>,
    pub error: Option<String>,
}

/// A dropped PDF that isn't a statement: offered in the Add document sheet.
pub fn offer(app: &AppHandle, path: &Path) {
    let payload = match read(app, path) {
        Ok(preview) => AddReady {
            preview: Some(preview),
            error: None,
        },
        Err(e) => AddReady {
            preview: None,
            error: Some(e.to_string()),
        },
    };
    if let Err(e) = app.emit(ADD_READY_EVENT, payload) {
        log::warn!("Couldn't offer a dropped document: {e}");
    }
}

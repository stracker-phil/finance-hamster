//! Viewing, changing and listing documents and vendors as Tauri commands.

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use ts_rs::TS;

use super::edit::{self, DocumentEdit};
use super::files;
use super::lifecycle;
use super::list::{self, DocumentGroup};
use super::payments::LineChoice;
use super::standing;
use super::vendors::{self, VendorsView};
use super::view::{self, DocumentView};
use crate::db::Source;
use crate::db::commands::announce;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::picked;
use crate::tr;

/// Moves the drafts' files after a write and announces it.
pub fn relocate(app: &AppHandle, state: &AppState) {
    let db = state.db();
    match files::relocate(&db, db.dir()) {
        Ok(Some(written)) => announce(app, &written),
        Ok(None) => {}
        Err(e) => log::warn!("Couldn't move document files: {:?}", e.kind()),
    }
}

#[tauri::command]
pub async fn document_view(state: State<'_, AppState>, id: String) -> AppResult<DocumentView> {
    view::document(
        &state.db(),
        &id,
        state.settings.get().number_format(),
        crate::date::system_order(),
    )
}

/// Changes one field of a draft; returns the label of the change, or null when nothing changed.
#[tauri::command]
pub async fn document_edit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    change: DocumentEdit,
) -> AppResult<Option<String>> {
    let written = edit::edit(
        &state.db(),
        &id,
        &change,
        chrono::Utc::now().timestamp_millis(),
        Source::Ui,
    )?;
    if let Some(written) = &written {
        announce(&app, written);
        relocate(&app, &state);
    }
    Ok(written.map(|w| w.label))
}

/// Asks for another PDF and gives it to the draft in place of its own (`replace::replace_pdf`); returns the label
/// of the change, or null when the panel was cancelled.
#[tauri::command]
pub async fn document_replace_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Option<String>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(tr!("Replace the PDF", "PDF ersetzen"))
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
    let bytes = picked::read(&path, picked::MAX_PDF_BYTES)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document.pdf".into());
    let db = state.db();
    let written = super::replace::replace_pdf(&db, db.dir(), &id, &bytes, &name, Source::Ui)?;
    announce(&app, &written);
    relocate(&app, &state);
    Ok(Some(written.label))
}

/// The bank lines the picker offers for a document: likely matches, or lines containing `query`.
#[tauri::command]
pub async fn document_line_options(
    state: State<'_, AppState>,
    id: String,
    query: String,
) -> AppResult<Vec<LineChoice>> {
    view::line_options(
        &state.db(),
        &id,
        &query,
        state.settings.get().number_format(),
        crate::date::system_order(),
    )
}

/// The year's drafts without a bank line, to give one a line from the tax year page.
#[tauri::command]
pub async fn documents_open(
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<Vec<super::open::OpenDocument>> {
    super::open::for_year(
        &state.db(),
        year,
        state.settings.get().number_format(),
        crate::date::system_order(),
    )
}

#[tauri::command]
pub async fn documents_list(
    state: State<'_, AppState>,
    query: String,
) -> AppResult<Vec<DocumentGroup>> {
    list::documents(
        &state.db(),
        &query,
        state.settings.get().number_format(),
        crate::date::system_order(),
    )
}

#[tauri::command]
pub async fn vendors_view(state: State<'_, AppState>) -> AppResult<VendorsView> {
    vendors::view(&state.db())
}

/// One change to a vendor (Settings → Vendors); returns the label of the change, null when nothing changed.
#[derive(serde::Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum VendorChange {
    /// The name and the default item together, as one undoable change.
    Save {
        name: String,
        key: Option<String>,
    },
    MergeInto {
        into: String,
    },
    Delete,
}

#[tauri::command]
pub async fn vendor_change(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    change: VendorChange,
) -> AppResult<Option<String>> {
    let written = match change {
        VendorChange::Save { name, key } => {
            vendors::save(&state.db(), &id, &name, key, Source::Ui)?
        }
        VendorChange::MergeInto { into } => {
            Some(vendors::merge(&state.db(), &id, &into, Source::Ui)?)
        }
        VendorChange::Delete => Some(vendors::delete(&state.db(), &id, Source::Ui)?),
    };
    if let Some(written) = &written {
        announce(&app, written);
        relocate(&app, &state);
    }
    Ok(written.map(|w| w.label))
}

/// A step in a document's life; returns the label of the change.
#[derive(serde::Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum DocumentStep {
    Finish,
    Unlock,
    Exclude { reason: String },
    Restore,
}

pub(super) fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[tauri::command]
pub async fn document_step(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    step: DocumentStep,
) -> AppResult<String> {
    let db = &state.db();
    let written = match step {
        DocumentStep::Finish => lifecycle::finish(db, &id, now(), Source::Ui)?,
        DocumentStep::Unlock => lifecycle::unlock(db, &id, now(), Source::Ui)?,
        DocumentStep::Exclude { reason } => {
            lifecycle::exclude(db, &id, &reason, now(), Source::Ui)?
        }
        DocumentStep::Restore => lifecycle::restore(db, &id, now(), Source::Ui)?,
    };
    announce(&app, &written);
    relocate(&app, &state);
    Ok(written.label)
}

/// A standing invoice's draft for the next tax year: the change's label and the draft to open.
#[derive(serde::Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Continued {
    pub label: String,
    pub id: String,
}

#[tauri::command]
pub async fn document_continue(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Continued> {
    let db = &state.db();
    let (written, id) = standing::continue_next_year(db, db.dir(), &id, now(), Source::Ui)?;
    announce(&app, &written);
    relocate(&app, &state);
    Ok(Continued {
        label: written.label,
        id,
    })
}

/// Deletes an excluded document for good; returns the label of the change.
#[tauri::command]
pub async fn document_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    reason: String,
    understood: bool,
) -> AppResult<String> {
    let db = state.db();
    let written = lifecycle::delete(
        &db,
        db.dir(),
        &id,
        &reason,
        understood,
        state.settings.get().archive_days,
        now(),
    )?;
    announce(&app, &written);
    Ok(written.label)
}

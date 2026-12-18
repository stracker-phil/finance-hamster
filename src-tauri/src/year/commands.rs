use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

use super::close::{self, CloseCheck};
use super::entries::{self, NewEntry};
use super::evidence::EvidenceChoice;
use super::page::{self, YearPage};
use super::report;
use crate::date::DateOrder;
use crate::db::Source;
use crate::db::commands::announce;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::write_file_atomically;
use crate::taxrules::model::Ruleset;
use crate::taxyears;

/// `query` filters the rows (the header's filter field).
#[tauri::command]
pub async fn year_page(
    state: State<'_, AppState>,
    year: i32,
    query: String,
) -> AppResult<YearPage> {
    page::page(
        &state.db(),
        year,
        &query,
        state.settings.get().number_format(),
        DateOrder::system(),
    )
}

/// Answers one of the year's questions; returns the label of the change, or null when nothing changed.
#[tauri::command]
pub async fn year_answer(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    question: String,
    value: String,
) -> AppResult<Option<String>> {
    let ruleset: Ruleset = serde_json::from_str(&open_year(&state, year)?.rules)?;
    let written = super::answers::answer(
        &state.db(),
        &ruleset,
        year,
        &question,
        &value,
        chrono::Utc::now().timestamp_millis(),
        Source::Ui,
    )?;
    if let Some(written) = &written {
        announce(&app, written);
    }
    Ok(written.map(|w| w.label))
}

/// The year's categories with whether each shows while recording.
#[tauri::command]
pub async fn year_categories(
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<Vec<super::hidden::CategoryChoice>> {
    let ruleset: Ruleset = serde_json::from_str(&year_row(&state, year)?.rules)?;
    let hidden = state
        .db()
        .read(|c| super::hidden::hidden(c, year, &ruleset))?;
    Ok(super::hidden::choices(&ruleset, &hidden))
}

/// Opens the page of the year's item `key` in the browser (ADR 0108); Hamster itself loads nothing.
#[tauri::command]
pub async fn year_open_link(state: State<'_, AppState>, year: i32, key: String) -> AppResult<()> {
    let ruleset: Ruleset = serde_json::from_str(&year_row(&state, year)?.rules)?;
    let url = ruleset.link_url(&key).ok_or_else(|| {
        AppError::NotFound(crate::tr!(
            "No page to open for {key}",
            "Keine Seite zum Öffnen für {key}"
        ))
    })?;
    crate::platform::browser::open(url)
}

/// Shows or hides a category while recording; the label of the change, or null when nothing changed.
#[tauri::command]
pub async fn year_set_category_shown(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    key: String,
    shown: bool,
) -> AppResult<Option<String>> {
    let ruleset: Ruleset = serde_json::from_str(&year_row(&state, year)?.rules)?;
    let written = super::hidden::set_shown(&state.db(), &ruleset, year, &key, shown)?;
    if let Some(written) = &written {
        announce(&app, written);
    }
    Ok(written.map(|w| w.label))
}

fn year_row(state: &AppState, year: i32) -> AppResult<taxyears::TaxYearRow> {
    state.db().read(|c| taxyears::row(c, year))?.ok_or_else(|| {
        AppError::NotFound(crate::tr!("No tax year {year}", "Kein Steuerjahr {year}"))
    })
}

/// The year's row, refused once the year is closed: its entries are frozen.
fn open_year(state: &AppState, year: i32) -> AppResult<taxyears::TaxYearRow> {
    let row = year_row(state, year)?;
    if row.state == taxyears::YearState::Closed {
        return Err(AppError::InvalidInput(crate::tr!(
            "Tax year {year} is closed",
            "Das Steuerjahr {year} ist abgeschlossen"
        )));
    }
    Ok(row)
}

/// `entry` with its evidence token swapped for the chosen file's path.
fn with_evidence_path(state: &AppState, entry: NewEntry) -> AppResult<NewEntry> {
    match entry {
        NewEntry::Amount {
            evidence: Some(token),
            item_key,
            date,
            amount,
            text,
        } => Ok(NewEntry::Amount {
            evidence: Some(state.evidence.path(&token)?.to_string_lossy().into_owned()),
            item_key,
            date,
            amount,
            text,
        }),
        other => Ok(other),
    }
}

/// Adds an amount or a trip; returns the label of the change.
#[tauri::command]
pub async fn year_entry_add(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    entry: NewEntry,
) -> AppResult<String> {
    let ruleset: Ruleset = serde_json::from_str(&open_year(&state, year)?.rules)?;
    let entry = with_evidence_path(&state, entry)?;
    let db = state.db();
    let written = entries::add(
        &db,
        db.dir(),
        &ruleset,
        year,
        &entry,
        chrono::Utc::now().timestamp_millis(),
        Source::Ui,
    )?;
    announce(&app, &written);
    Ok(written.label)
}

#[tauri::command]
pub async fn year_entry_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    id: String,
) -> AppResult<String> {
    open_year(&state, year)?;
    let written = entries::delete(&state.db(), year, &id, Source::Ui)?;
    announce(&app, &written);
    Ok(written.label)
}

/// Asks for an evidence PDF and keeps it under a token; None when cancelled.
#[tauri::command]
pub async fn year_evidence_choose(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<EvidenceChoice>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(crate::tr!("Choose the Evidence PDF", "Nachweis-PDF wählen"))
        .add_filter("PDF", &["pdf"])
        .pick_file(move |path| {
            let _ = tx.send(path);
        });
    let chosen = rx.await.map_err(|_| {
        AppError::Io(crate::tr!(
            "The file panel closed without an answer",
            "Das Dateifenster wurde ohne Antwort geschlossen"
        ))
    })?;
    Ok(chosen
        .map(chosen_path)
        .transpose()?
        .map(|path| state.evidence.put(path)))
}

fn chosen_path(path: FilePath) -> AppResult<PathBuf> {
    path.into_path().map_err(|e| {
        AppError::Io(crate::tr!(
            "The chosen file isn't a file path: {e}",
            "Die gewählte Datei ist kein Dateipfad: {e}"
        ))
    })
}

/// Attaches the PDF chosen under `token` to an amount; returns the label of the change.
#[tauri::command]
pub async fn year_entry_attach(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    id: String,
    token: String,
) -> AppResult<String> {
    open_year(&state, year)?;
    let path = state.evidence.path(&token)?;
    let db = state.db();
    let written = entries::attach(&db, db.dir(), year, &id, &path, Source::Ui)?;
    announce(&app, &written);
    Ok(written.label)
}

/// Opens an amount's evidence PDF in the default viewer.
#[tauri::command]
pub async fn year_evidence_open(
    state: State<'_, AppState>,
    year: i32,
    id: String,
) -> AppResult<()> {
    let db = state.db();
    let path = entries::evidence_path(&db, db.dir(), year, &id)?;
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't open {}: {e}",
            "{} ließ sich nicht öffnen: {e}",
            path.display()
        ))
    })
}

#[tauri::command]
pub async fn year_close_check(state: State<'_, AppState>, year: i32) -> AppResult<CloseCheck> {
    let page = page::page(
        &state.db(),
        year,
        "",
        state.settings.get().number_format(),
        DateOrder::system(),
    )?;
    Ok(close::check(&page))
}

/// Closes the year, storing its snapshot and summary PDF; returns the label of the change.
#[tauri::command]
pub async fn year_close(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<String> {
    let db = state.db();
    let written = close::close(
        &db,
        db.dir(),
        year,
        state.settings.get().number_format(),
        DateOrder::system(),
        chrono::Local::now().date_naive(),
        chrono::Utc::now().timestamp_millis(),
        Source::Ui,
    )?;
    announce(&app, &written);
    Ok(written.label)
}

#[tauri::command]
pub async fn year_reopen(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<String> {
    let written = close::reopen(&state.db(), year, Source::Ui)?;
    announce(&app, &written);
    Ok(written.label)
}

/// Opens the newest snapshot's summary PDF in the default viewer.
#[tauri::command]
pub async fn year_open_snapshot(state: State<'_, AppState>, year: i32) -> AppResult<()> {
    let db = state.db();
    let path = close::snapshot_file(&db, db.dir(), year)?;
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| {
        AppError::Internal(crate::tr!(
            "Couldn't open {}: {e}",
            "{} ließ sich nicht öffnen: {e}",
            path.display()
        ))
    })
}

/// What a bundle of the year's documents would hold.
#[tauri::command]
pub async fn year_export_contents(
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<report::bundle::BundleContents> {
    let db = state.db();
    let made = report::Made::Exported(chrono::Local::now().date_naive());
    let report = report::build(&db, year, made)?;
    report::bundle::contents(&db, db.dir(), &report)
}

/// `2026-ANV-summary.pdf`, or `2026-ANV-with-documents.pdf` when documents follow the report.
pub fn export_file_name(year: i32, parts: report::bundle::BundleParts) -> String {
    let kind = if parts.receipts || parts.others {
        "with-documents"
    } else {
        "summary"
    };
    format!("{year}-ANV-{kind}.pdf")
}

/// Asks where to save the year's report PDF, followed by the documents of `parts`, writes it and shows it in
/// Finder; false when cancelled.
#[tauri::command]
pub async fn year_export(
    app: AppHandle,
    year: i32,
    parts: report::bundle::BundleParts,
) -> AppResult<bool> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(crate::tr!(
            "Export Tax Year {year}",
            "Steuerjahr {year} exportieren"
        ))
        .set_file_name(export_file_name(year, parts))
        .add_filter("PDF", &["pdf"])
        .save_file(move |path| {
            let _ = tx.send(path);
        });
    let chosen = rx.await.map_err(|_| {
        AppError::Io(crate::tr!(
            "The file panel closed without an answer",
            "Das Dateifenster wurde ohne Antwort geschlossen"
        ))
    })?;
    let Some(path) = chosen.map(chosen_path).transpose()? else {
        return Ok(false);
    };
    let state = app.state::<AppState>();
    let db = state.db();
    let made = report::Made::Exported(chrono::Local::now().date_naive());
    let report = report::build(&db, year, made)?;
    let owner = state.settings.get().report_owner();
    let bytes = if parts.any() {
        report::bundle::pdf(&db, db.dir(), &report, &owner, parts)?
    } else {
        report::pdf(&report, &owner)
    };
    // The owner's folder keeps its permissions: only the app's own folders are made private.
    write_file_atomically(&path, &bytes)?;
    // The PDF is saved by now; a failed reveal must not report the export as failed.
    if tauri_plugin_opener::reveal_item_in_dir(&path).is_err() {
        log::warn!("Couldn't show the exported PDF in Finder");
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    fn state() -> (tempfile::TempDir, AppState) {
        let root = temp_config_dir();
        let profile = root.path().join("profiles").join("first");
        std::fs::create_dir_all(&profile).unwrap();
        let state = AppState::open(root.path(), &profile).unwrap();
        (root, state)
    }

    fn amount(evidence: Option<String>) -> NewEntry {
        NewEntry::Amount {
            item_key: "books".into(),
            date: "2026-10-14".into(),
            amount: "12,50".into(),
            text: "Manual".into(),
            evidence,
        }
    }

    #[test]
    fn the_export_is_named_summary_unless_documents_follow_the_report() {
        use report::bundle::BundleParts;

        for (receipts, others, notes, expected) in [
            (false, false, false, "2026-ANV-summary.pdf"),
            (false, false, true, "2026-ANV-summary.pdf"),
            (true, false, false, "2026-ANV-with-documents.pdf"),
            (false, true, false, "2026-ANV-with-documents.pdf"),
            (true, true, false, "2026-ANV-with-documents.pdf"),
            (true, true, true, "2026-ANV-with-documents.pdf"),
        ] {
            let parts = BundleParts {
                receipts,
                others,
                notes,
            };
            assert_eq!(
                export_file_name(2026, parts),
                expected,
                "receipts {receipts}, others {others}, notes {notes}"
            );
        }
    }

    #[test]
    fn the_export_name_carries_the_year() {
        assert_eq!(
            export_file_name(2031, report::bundle::BundleParts::default()),
            "2031-ANV-summary.pdf"
        );
    }

    #[test]
    fn an_amount_with_a_token_gets_the_chosen_files_path_instead() {
        let (_root, state) = state();
        let token = state
            .evidence
            .put(PathBuf::from("/demo/scans/manual.pdf"))
            .token;

        let entry = with_evidence_path(&state, amount(Some(token))).unwrap();

        assert_eq!(entry, amount(Some("/demo/scans/manual.pdf".into())));
    }

    #[test]
    fn an_amount_with_an_unknown_token_is_not_found() {
        let (_root, state) = state();

        let err = with_evidence_path(&state, amount(Some("gone".into()))).unwrap_err();

        assert_eq!(err.kind(), crate::error::ErrorKind::NotFound);
    }

    #[test]
    fn entries_without_evidence_pass_unchanged() {
        let (_root, state) = state();
        let trip = NewEntry::Trip {
            item_key: "parking".into(),
            date: "2026-10-14".into(),
            km: "12".into(),
            text: "Client visit".into(),
        };

        assert_eq!(
            with_evidence_path(&state, amount(None)).unwrap(),
            amount(None)
        );
        assert_eq!(with_evidence_path(&state, trip.clone()).unwrap(), trip);
    }

    #[test]
    fn a_token_stays_usable_after_the_add_so_a_failed_one_can_be_tried_again() {
        let (_root, state) = state();
        let token = state.evidence.put(PathBuf::from("/demo/a.pdf")).token;

        with_evidence_path(&state, amount(Some(token.clone()))).unwrap();

        assert_eq!(
            state.evidence.path(&token).unwrap(),
            PathBuf::from("/demo/a.pdf")
        );
    }
}

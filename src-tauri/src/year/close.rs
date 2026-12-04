//! Closing a tax year: drafts and undated documents block it, missing invoices and unanswered questions only
//! warn. Closing stores a snapshot of what the year counted with a summary PDF in `snapshots/`; afterwards the
//! year is read-only until Reopen, which keeps the snapshot.

use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::page::{self, AttentionKind, RowKind, YearPage};
use super::report::{self, Made};
use super::year_notes;
use crate::date::DateOrder;
use crate::db::{Change, Db, Op, Source, Written};
use crate::documents::store as documents;
use crate::error::{AppError, AppResult};
use crate::settings::{NumberFormat, ReportOwner};
use crate::store::json_file::write_private_file;
use crate::taxyears::{self, TaxYearRow, YearState};
use chrono::NaiveDate;

pub const SNAPSHOTS: &str = "snapshots";
const FOLDER: &str = "snapshots";

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct CloseCheck {
    /// What has to be done first: drafts, undated documents.
    pub blockers: Vec<String>,
    /// What is allowed but worth knowing: missing invoices, unanswered questions.
    pub warnings: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SnapshotKennzahl {
    pub kz: String,
    pub name: String,
    pub copy: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SnapshotDocument {
    pub id: String,
    pub title: String,
    pub file: String,
    pub hash: String,
    pub kz: String,
    pub amount: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SnapshotRow {
    pub id: String,
    pub year: i32,
    pub closed_at: i64,
    pub ruleset: String,
    pub total: String,
    /// `SnapshotKennzahl`s as JSON.
    pub kennzahlen: String,
    /// `SnapshotDocument`s as JSON, depreciation slices among them.
    pub documents: String,
    /// The summary PDF, relative to the data folder.
    pub file: String,
    /// The year's notes as a PDF, relative to the data folder; None when it had none (ADR 0100).
    pub notes_file: Option<String>,
}

pub fn check(page: &YearPage) -> CloseCheck {
    let count = |kind| page.attention.iter().filter(|a| a.kind == kind).count();
    let mut blockers = Vec::new();
    let drafts = count(AttentionKind::Draft);
    if drafts > 0 {
        blockers.push(crate::tr_plural!(
            drafts,
            "{drafts} draft to finish",
            "{drafts} drafts to finish",
            "{drafts} Entwurf fertigzumachen",
            "{drafts} Entwürfe fertigzumachen"
        ));
    }
    let undated = count(AttentionKind::Undated);
    if undated > 0 {
        blockers.push(crate::tr_plural!(
            undated,
            "{undated} document without a payment date",
            "{undated} documents without a payment date",
            "{undated} Beleg ohne Zahlungsdatum",
            "{undated} Belege ohne Zahlungsdatum"
        ));
    }
    let mut warnings = Vec::new();
    let missing = count(AttentionKind::MissingInvoice);
    if missing > 0 {
        warnings.push(crate::tr_plural!(
            missing,
            "{missing} payment without the invoice won't count",
            "{missing} payments without the invoice won't count",
            "{missing} Zahlung ohne Rechnung zählt nicht",
            "{missing} Zahlungen ohne Rechnung zählen nicht"
        ));
    }
    let open = page.questions.iter().filter(|q| !q.answered).count();
    if open > 0 {
        warnings.push(crate::tr_plural!(
            open,
            "{open} question unanswered",
            "{open} questions unanswered",
            "{open} Frage unbeantwortet",
            "{open} Fragen unbeantwortet"
        ));
    }
    CloseCheck { blockers, warnings }
}

fn year_row(db: &Db, year: i32) -> AppResult<TaxYearRow> {
    db.read(|c| taxyears::row(c, year))?.ok_or_else(|| {
        AppError::NotFound(crate::tr!("No tax year {year}", "Kein Steuerjahr {year}"))
    })
}

/// The first free `<year>-<what>[-n].pdf` in `snapshots/`.
fn free_name(config_dir: &Path, year: i32, what: &str) -> String {
    let mut name = format!("{FOLDER}/{year}-{what}.pdf");
    let mut n = 2;
    while config_dir.join(&name).exists() {
        name = format!("{FOLDER}/{year}-{what}-{n}.pdf");
        n += 1;
    }
    name
}

/// Writes the summary PDF; returns its path relative to the data folder.
fn write_summary(db: &Db, config_dir: &Path, year: i32, closed_on: NaiveDate) -> AppResult<String> {
    let report = report::build(db, year, Made::Closing(closed_on))?;
    let file = free_name(config_dir, year, "summary");
    let path = config_dir.join(&file);
    write_private_file(&path, &report::pdf(&report, &ReportOwner::default()))?;
    Ok(file)
}

/// Writes the year's notes as a PDF; None without notes.
fn write_notes(db: &Db, config_dir: &Path, year: i32) -> AppResult<Option<String>> {
    let text = year_notes::text(db, year)?;
    if year_notes::is_blank(&text) {
        return Ok(None);
    }
    let file = free_name(config_dir, year, "notes");
    write_private_file(
        &config_dir.join(&file),
        &report::notes_pdf::pdf(year, &text, &ReportOwner::default(), None),
    )?;
    Ok(Some(file))
}

fn snapshot_kennzahlen(page: &YearPage) -> Vec<SnapshotKennzahl> {
    page.kennzahlen
        .iter()
        .filter(|k| !k.reported)
        .map(|k| SnapshotKennzahl {
            kz: k.kz.clone(),
            name: k.name.clone(),
            copy: k.copy.clone(),
        })
        .collect()
}

fn snapshot_documents(db: &Db, page: &YearPage) -> AppResult<Vec<SnapshotDocument>> {
    let all = db.read(documents::documents)?;
    Ok(page
        .kennzahlen
        .iter()
        .flat_map(|kz| kz.rows.iter().map(move |row| (kz, row)))
        .filter(|(_, row)| row.kind == RowKind::Document)
        .filter_map(|(kz, row)| {
            let doc = all.iter().find(|d| d.id == row.id)?;
            Some(SnapshotDocument {
                id: doc.id.clone(),
                title: row.title.clone(),
                file: doc.file.clone(),
                hash: doc.file_hash.clone(),
                kz: kz.kz.clone(),
                amount: row.amount.clone(),
            })
        })
        .collect())
}

/// Closes an open year: writes its summary PDF, dated `closed_on`, and the snapshot row in one op.
#[allow(clippy::too_many_arguments)]
pub fn close(
    db: &Db,
    config_dir: &Path,
    year: i32,
    number: NumberFormat,
    order: DateOrder,
    closed_on: NaiveDate,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let before = year_row(db, year)?;
    if before.state == YearState::Closed {
        return Err(AppError::InvalidInput(crate::tr!(
            "Tax year {year} is closed already",
            "Das Steuerjahr {year} ist schon abgeschlossen"
        )));
    }
    let page = page::page(db, year, "", number, order)?;
    let blockers = check(&page).blockers;
    if !blockers.is_empty() {
        let blockers = blockers.join(", ");
        return Err(AppError::InvalidInput(crate::tr!(
            "Before closing: {blockers}",
            "Vor dem Abschließen: {blockers}"
        )));
    }
    let file = write_summary(db, config_dir, year, closed_on)?;
    let notes_file = write_notes(db, config_dir, year)?;
    let snapshot = SnapshotRow {
        id: uuid::Uuid::new_v4().to_string(),
        year,
        closed_at: now,
        ruleset: before.ruleset.clone(),
        total: page.total.clone(),
        kennzahlen: serde_json::to_string(&snapshot_kennzahlen(&page))?,
        documents: serde_json::to_string(&snapshot_documents(db, &page)?)?,
        file,
        notes_file,
    };
    let after = TaxYearRow {
        state: YearState::Closed,
        closed_at: Some(now),
        ..before.clone()
    };
    let label = crate::tr!("Close Tax Year {year}", "Steuerjahr {year} abschließen");
    db.write(
        Op::new(
            label,
            vec![
                Change::insert(SNAPSHOTS, &snapshot)?,
                Change::update(taxyears::TABLE, &before, &after)?,
            ],
        ),
        source,
    )
}

/// Opens a closed year again; its snapshots stay. A year that follows the built-in rules takes on a newer
/// built-in version in the same step, as launching would have while it was closed.
pub fn reopen(db: &Db, year: i32, source: Source) -> AppResult<Written> {
    let before = year_row(db, year)?;
    if before.state == YearState::Open {
        return Err(AppError::InvalidInput(crate::tr!(
            "Tax year {year} is open",
            "Das Steuerjahr {year} ist offen"
        )));
    }
    let opened = TaxYearRow {
        state: YearState::Open,
        closed_at: None,
        ..before.clone()
    };
    let used = db.read(crate::taxrules::used_keys)?;
    let after =
        crate::taxrules::with_newer_builtin(&opened, &used, chrono::Utc::now().timestamp_millis());
    db.write(
        Op::new(
            crate::tr!("Reopen Tax Year {year}", "Steuerjahr {year} wieder öffnen"),
            vec![Change::update(taxyears::TABLE, &before, &after)?],
        ),
        source,
    )
}

/// A file column of the year's newest snapshot; None without a snapshot or a value.
fn newest_snapshot_file(db: &Db, year: i32, column: &str) -> AppResult<Option<String>> {
    db.read(|c| {
        Ok(c.query_row(
            &format!(
                "SELECT {column} FROM {SNAPSHOTS} WHERE year = ? ORDER BY closed_at DESC LIMIT 1"
            ),
            [year],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
    })
}

/// The newest snapshot's summary PDF of a year.
pub fn snapshot_file(db: &Db, config_dir: &Path, year: i32) -> AppResult<PathBuf> {
    let file = newest_snapshot_file(db, year, "file")?;
    file.map(|f| config_dir.join(f)).ok_or_else(|| {
        AppError::NotFound(crate::tr!(
            "Tax year {year} has no snapshot",
            "Das Steuerjahr {year} hat keinen Schnappschuss"
        ))
    })
}

/// The PDF of the notes the year's newest snapshot kept; None when it kept none.
pub fn snapshot_notes(db: &Db, config_dir: &Path, year: i32) -> AppResult<Option<PathBuf>> {
    Ok(newest_snapshot_file(db, year, "notes_file")?.map(|f| config_dir.join(f)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::store::DocState;
    use crate::platform::pdf::Pdf;
    use crate::statements::file_hash;
    use crate::year::page::{AttentionView, QuestionView};
    use crate::year::tests::{add_document, open_year};

    fn closed_on() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 13).unwrap()
    }

    fn bare_page(attention: &[AttentionKind], questions: &[bool]) -> YearPage {
        YearPage {
            year: 2026,
            ruleset: "2026 v1".into(),
            state: YearState::Open,
            total: "€0.00".into(),
            progress: String::new(),
            progress_percent: 0,
            pauschale_note: None,
            refund_estimate: None,
            questions: questions
                .iter()
                .enumerate()
                .map(|(i, answered)| QuestionView {
                    id: format!("q{i}"),
                    label: format!("Question {i}"),
                    help: None,
                    unit: None,
                    value: String::new(),
                    placeholder: String::new(),
                    answered: *answered,
                    source: None,
                    read_only: false,
                    whole_number: false,
                })
                .collect(),
            attention: attention
                .iter()
                .enumerate()
                .map(|(i, kind)| AttentionView {
                    kind: *kind,
                    title: format!("Entry {i}"),
                    detail: String::new(),
                    document_id: None,
                    entry_id: None,
                    line_id: None,
                })
                .collect(),
            kennzahlen: Vec::new(),
            filing: Vec::new(),
            filing_order: Vec::new(),
            months: Vec::new(),
            entry_date: "2026-12-31".into(),
            archived: 0,
        }
    }

    fn finished(db: &Db, id: &str, item: &str, date: &str, cents: i64, share: i64) {
        add_document(db, id, |d| {
            d.item_key = Some(item.into());
            d.pay_date = Some(date.into());
            d.paid_cents = Some(cents);
            d.work_share = share;
        });
    }

    fn close_2026(db: &Db, dir: &Path, now: i64) -> AppResult<Written> {
        close(
            db,
            dir,
            2026,
            NumberFormat::DotDecimal,
            DateOrder::DayFirst,
            closed_on(),
            now,
            Source::Ui,
        )
    }

    fn year_page(db: &Db) -> YearPage {
        page::page(db, 2026, "", NumberFormat::DotDecimal, DateOrder::DayFirst).unwrap()
    }

    fn year_state(db: &Db) -> (YearState, Option<i64>) {
        let row = db.read(|c| taxyears::row(c, 2026)).unwrap().unwrap();
        (row.state, row.closed_at)
    }

    fn snapshots(db: &Db) -> Vec<SnapshotRow> {
        db.read(|c| {
            let mut query = c.prepare(&format!(
                "SELECT id, year, closed_at, ruleset, total, kennzahlen, documents, file, notes_file
                 FROM {SNAPSHOTS} ORDER BY closed_at"
            ))?;
            let rows = query.query_map([], |r| {
                Ok(SnapshotRow {
                    id: r.get(0)?,
                    year: r.get(1)?,
                    closed_at: r.get(2)?,
                    ruleset: r.get(3)?,
                    total: r.get(4)?,
                    kennzahlen: r.get(5)?,
                    documents: r.get(6)?,
                    file: r.get(7)?,
                    notes_file: r.get(8)?,
                })
            })?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap()
    }

    fn two_documents_year() -> (tempfile::TempDir, Db) {
        let (dir, db) = open_year();
        finished(&db, "doc-a", "books", "2026-10-14", 4_690, 100);
        finished(&db, "doc-b", "phone", "2026-11-02", 12_000, 60);
        (dir, db)
    }

    #[test]
    fn a_year_without_attention_has_neither_blockers_nor_warnings() {
        assert_eq!(
            check(&bare_page(&[], &[true])),
            CloseCheck {
                blockers: vec![],
                warnings: vec![]
            }
        );
    }

    #[test]
    fn drafts_and_undated_documents_block_and_missing_invoices_and_open_questions_warn() {
        use AttentionKind::{Draft, MissingInvoice, Undated};
        let page = bare_page(
            &[Draft, Undated, MissingInvoice, Draft, MissingInvoice],
            &[false, true, false],
        );

        assert_eq!(
            check(&page),
            CloseCheck {
                blockers: vec![
                    "2 drafts to finish".into(),
                    "1 document without a payment date".into()
                ],
                warnings: vec![
                    "2 payments without the invoice won't count".into(),
                    "2 questions unanswered".into()
                ],
            }
        );
    }

    #[test]
    fn counts_of_one_use_the_singular() {
        use AttentionKind::{Draft, MissingInvoice, Undated};
        let page = bare_page(&[Draft, Undated, MissingInvoice], &[false]);

        assert_eq!(
            check(&page),
            CloseCheck {
                blockers: vec![
                    "1 draft to finish".into(),
                    "1 document without a payment date".into()
                ],
                warnings: vec![
                    "1 payment without the invoice won't count".into(),
                    "1 question unanswered".into()
                ],
            }
        );
    }

    #[test]
    fn several_undated_documents_use_the_plural() {
        let page = bare_page(&[AttentionKind::Undated, AttentionKind::Undated], &[]);

        assert_eq!(
            check(&page).blockers,
            vec!["2 documents without a payment date".to_string()]
        );
    }

    #[test]
    fn the_check_reads_in_german_with_singular_and_plural() {
        use crate::i18n::with_lang;
        use crate::settings::Language;
        use AttentionKind::{Draft, MissingInvoice, Undated};

        let one = with_lang(Language::De, || {
            check(&bare_page(&[Draft, Undated, MissingInvoice], &[false]))
        });
        let many = with_lang(Language::De, || {
            check(&bare_page(
                &[
                    Draft,
                    Draft,
                    Undated,
                    Undated,
                    MissingInvoice,
                    MissingInvoice,
                ],
                &[false, false],
            ))
        });

        assert_eq!(
            one,
            CloseCheck {
                blockers: vec![
                    "1 Entwurf fertigzumachen".into(),
                    "1 Beleg ohne Zahlungsdatum".into()
                ],
                warnings: vec![
                    "1 Zahlung ohne Rechnung zählt nicht".into(),
                    "1 Frage unbeantwortet".into()
                ],
            }
        );
        assert_eq!(
            many,
            CloseCheck {
                blockers: vec![
                    "2 Entwürfe fertigzumachen".into(),
                    "2 Belege ohne Zahlungsdatum".into()
                ],
                warnings: vec![
                    "2 Zahlungen ohne Rechnung zählen nicht".into(),
                    "2 Fragen unbeantwortet".into()
                ],
            }
        );
    }

    #[test]
    fn closing_in_german_labels_the_op_in_german() {
        let (dir, db) = two_documents_year();

        let written = crate::i18n::with_lang(crate::settings::Language::De, || {
            close_2026(&db, dir.path(), 500).unwrap()
        });

        assert_eq!(written.label, "Steuerjahr 2026 abschließen");
    }

    #[test]
    fn closing_a_closed_year_fails_in_the_current_language() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();

        let english = close_2026(&db, dir.path(), 600).unwrap_err();
        let german = crate::i18n::with_lang(crate::settings::Language::De, || {
            close_2026(&db, dir.path(), 600).unwrap_err()
        });

        assert_eq!(
            english,
            AppError::InvalidInput("Tax year 2026 is closed already".into())
        );
        assert_eq!(
            german,
            AppError::InvalidInput("Das Steuerjahr 2026 ist schon abgeschlossen".into())
        );
    }

    #[test]
    fn the_check_serializes_in_camel_case() {
        assert_eq!(
            serde_json::to_value(check(&bare_page(&[AttentionKind::Draft], &[false]))).unwrap(),
            serde_json::json!({
                "blockers": ["1 draft to finish"],
                "warnings": ["1 question unanswered"]
            })
        );
    }

    #[test]
    fn closing_marks_the_year_closed_with_the_time_and_labels_the_op() {
        let (dir, db) = two_documents_year();

        let written = close_2026(&db, dir.path(), 500).unwrap();

        assert_eq!(written.label, "Close Tax Year 2026");
        assert_eq!(year_state(&db), (YearState::Closed, Some(500)));
    }

    #[test]
    fn closing_labels_the_op_plainly_even_when_the_rules_still_have_ask_blocks() {
        let mut asking = crate::year::tests::rules();
        crate::test_support::rules::set(
            &mut asking,
            "/items/0/ask",
            serde_json::json!({ "order": 1, "question": "Did you buy books?" }),
        );
        let (dir, db) = crate::year::tests::open_year_with(&asking);

        let written = close_2026(&db, dir.path(), 500).unwrap();

        assert_eq!(written.label, "Close Tax Year 2026");
    }

    #[test]
    fn closing_stores_a_snapshot_of_what_the_year_counted() {
        let (dir, db) = two_documents_year();

        close_2026(&db, dir.path(), 500).unwrap();

        let stored = snapshots(&db);
        assert_eq!(stored.len(), 1);
        let snapshot = &stored[0];
        assert_eq!(snapshot.year, 2026);
        assert_eq!(snapshot.closed_at, 500);
        assert_eq!(snapshot.ruleset, "2026 v1");
        assert_eq!(snapshot.total, "€118.90");
        assert_eq!(snapshot.file, "snapshots/2026-summary.pdf");
        assert_eq!(
            serde_json::from_str::<Vec<SnapshotKennzahl>>(&snapshot.kennzahlen).unwrap(),
            [
                ("720", "Books", "46,90"),
                ("721", "Phone", "72,00"),
                ("722", "Tips", "0,00"),
                ("724", "Parking", "0,00"),
            ]
            .map(|(kz, name, copy)| SnapshotKennzahl {
                kz: kz.into(),
                name: name.into(),
                copy: copy.into()
            })
        );
        assert_eq!(
            serde_json::from_str::<Vec<SnapshotDocument>>(&snapshot.documents).unwrap(),
            [("doc-a", "720", "€46.90"), ("doc-b", "721", "€72.00")].map(|(id, kz, amount)| {
                SnapshotDocument {
                    id: id.into(),
                    title: id.into(),
                    file: format!("docs/inbox/{id}.pdf"),
                    hash: file_hash(id.as_bytes()),
                    kz: kz.into(),
                    amount: amount.into(),
                }
            })
        );
    }

    #[test]
    fn closing_writes_the_summary_pdf_the_report_would_export() {
        let (dir, db) = two_documents_year();

        close_2026(&db, dir.path(), 500).unwrap();

        let bytes = std::fs::read(dir.path().join("snapshots/2026-summary.pdf")).unwrap();
        let expected = report::pdf(
            &report::build(&db, 2026, Made::Closing(closed_on())).unwrap(),
            &ReportOwner::default(),
        );
        assert_eq!(bytes, expected);
        let pages = Pdf::from_bytes(&bytes).unwrap().text_pages().unwrap();
        assert!(
            pages[0].join("\n").contains("Abgeschlossen am 13.11.2026"),
            "{pages:?}"
        );
    }

    #[test]
    fn the_summary_pdf_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, db) = two_documents_year();

        close_2026(&db, dir.path(), 500).unwrap();

        let path = dir.path().join("snapshots/2026-summary.pdf");
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
    }

    #[test]
    fn unanswered_questions_and_missing_invoices_do_not_stop_a_close() {
        let (dir, db) = open_year();
        let before = year_page(&db);
        assert_eq!(check(&before).warnings, ["2 questions unanswered"]);

        close_2026(&db, dir.path(), 500).unwrap();

        assert_eq!(year_state(&db).0, YearState::Closed);
    }

    #[test]
    fn a_closed_year_cannot_be_closed_again() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();

        let err = close_2026(&db, dir.path(), 600).unwrap_err();

        assert_eq!(
            err,
            AppError::InvalidInput("Tax year 2026 is closed already".into())
        );
        assert_eq!(snapshots(&db).len(), 1);
        assert_eq!(year_state(&db), (YearState::Closed, Some(500)));
    }

    #[test]
    fn blockers_refuse_the_close_and_leave_everything_untouched() {
        let (dir, db) = open_year();
        add_document(&db, "doc-d", |d| {
            d.state = DocState::Draft;
            d.item_key = Some("books".into());
            d.pay_date = Some("2026-03-03".into());
        });
        add_document(&db, "doc-u", |d| {
            d.state = DocState::Draft;
            d.item_key = Some("books".into());
        });

        let err = close_2026(&db, dir.path(), 500).unwrap_err();

        assert_eq!(
            err,
            AppError::InvalidInput(
                "Before closing: 1 draft to finish, 1 document without a payment date".into()
            )
        );
        assert_eq!(year_state(&db), (YearState::Open, None));
        assert!(snapshots(&db).is_empty());
        assert!(!dir.path().join("snapshots").exists());
    }

    #[test]
    fn a_year_that_does_not_exist_is_not_found_to_close_or_reopen() {
        let (dir, db) = open_year();

        let closing = close(
            &db,
            dir.path(),
            2031,
            NumberFormat::DotDecimal,
            DateOrder::DayFirst,
            closed_on(),
            1,
            Source::Ui,
        );

        assert!(matches!(closing, Err(AppError::NotFound(_))), "{closing:?}");
        assert!(matches!(
            reopen(&db, 2031, Source::Ui),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn the_summary_of_a_year_closed_again_is_numbered() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();
        reopen(&db, 2026, Source::Ui).unwrap();

        close_2026(&db, dir.path(), 600).unwrap();
        reopen(&db, 2026, Source::Ui).unwrap();
        close_2026(&db, dir.path(), 700).unwrap();

        let files: Vec<String> = snapshots(&db).into_iter().map(|s| s.file).collect();
        assert_eq!(
            files,
            [
                "snapshots/2026-summary.pdf",
                "snapshots/2026-summary-2.pdf",
                "snapshots/2026-summary-3.pdf"
            ]
        );
        for file in &files {
            assert!(dir.path().join(file).exists(), "{file}");
        }
    }

    #[test]
    fn undoing_a_close_reopens_the_year_and_drops_the_snapshot_but_keeps_the_file() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();

        db.undo().unwrap().unwrap();

        assert_eq!(year_state(&db), (YearState::Open, None));
        assert!(snapshots(&db).is_empty());
        assert!(dir.path().join("snapshots/2026-summary.pdf").exists());
    }

    #[test]
    fn reopening_opens_the_year_again_and_keeps_its_snapshot() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();

        let written = reopen(&db, 2026, Source::Ui).unwrap();

        assert_eq!(written.label, "Reopen Tax Year 2026");
        assert_eq!(year_state(&db), (YearState::Open, None));
        assert_eq!(snapshots(&db).len(), 1);
    }

    fn bundled_2026() -> &'static str {
        crate::taxrules::files::bundled(2026).unwrap()
    }

    fn bundled_2026_version() -> String {
        crate::taxrules::check::read(bundled_2026(), &std::collections::BTreeSet::new())
            .unwrap()
            .ruleset
    }

    /// The bundled 2026 rules with an older version name.
    fn older_2026_text() -> String {
        let mut rules: serde_json::Value = serde_json::from_str(bundled_2026()).unwrap();
        crate::test_support::rules::set(&mut rules, "/ruleset", serde_json::json!("2026 v0"));
        crate::test_support::rules::rules_text(&rules)
    }

    fn closed_2026_row(source: taxyears::RulesSource) -> TaxYearRow {
        TaxYearRow {
            state: YearState::Closed,
            closed_at: Some(500),
            rules_source: source,
            ..TaxYearRow::new(2026, "2026 v0".into(), older_2026_text(), 1)
        }
    }

    fn db_with_row(row: &TaxYearRow) -> (tempfile::TempDir, Db) {
        let (dir, db) = crate::statements::import_tests::open_with_accounts();
        crate::year::tests::insert(&db, taxyears::TABLE, row);
        (dir, db)
    }

    fn stored_2026(db: &Db) -> TaxYearRow {
        db.read(|c| taxyears::row(c, 2026)).unwrap().unwrap()
    }

    #[test]
    fn reopening_a_built_in_year_moves_it_to_the_newer_built_in_rules_in_one_op() {
        let closed = closed_2026_row(taxyears::RulesSource::Builtin);
        let (_dir, db) = db_with_row(&closed);

        reopen(&db, 2026, Source::Ui).unwrap();

        let reopened = stored_2026(&db);
        assert_eq!(reopened.state, YearState::Open);
        assert_eq!(reopened.closed_at, None);
        assert_eq!(reopened.ruleset, bundled_2026_version());
        assert_eq!(reopened.rules, bundled_2026());
        assert_eq!(reopened.rules_source, taxyears::RulesSource::Builtin);

        db.undo().unwrap().unwrap();

        assert_eq!(stored_2026(&db), closed);
    }

    #[test]
    fn reopening_a_year_with_own_rules_keeps_them() {
        let closed = closed_2026_row(taxyears::RulesSource::Own);
        let (_dir, db) = db_with_row(&closed);

        reopen(&db, 2026, Source::Ui).unwrap();

        assert_eq!(
            stored_2026(&db),
            TaxYearRow {
                state: YearState::Open,
                closed_at: None,
                ..closed
            }
        );
    }

    #[test]
    fn reopening_keeps_the_old_built_in_rules_when_the_newer_version_fails_the_checks() {
        let (_dir, db) = crate::statements::import_tests::open_with_accounts();
        add_document(&db, "doc-retired", |d| {
            d.item_key = Some("item_missing_from_bundled_rules".into());
            d.pay_date = Some("2026-03-03".into());
            d.paid_cents = Some(1_000);
        });
        let closed = closed_2026_row(taxyears::RulesSource::Builtin);
        crate::year::tests::insert(&db, taxyears::TABLE, &closed);

        reopen(&db, 2026, Source::Ui).unwrap();

        assert_eq!(
            stored_2026(&db),
            TaxYearRow {
                state: YearState::Open,
                closed_at: None,
                ..closed
            }
        );
    }

    #[test]
    fn an_open_year_cannot_be_reopened() {
        let (_dir, db) = open_year();

        assert_eq!(
            reopen(&db, 2026, Source::Ui).unwrap_err(),
            AppError::InvalidInput("Tax year 2026 is open".into())
        );
    }

    #[test]
    fn undoing_a_reopen_closes_the_year_again_with_its_time() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();
        reopen(&db, 2026, Source::Ui).unwrap();

        db.undo().unwrap().unwrap();

        assert_eq!(year_state(&db), (YearState::Closed, Some(500)));
    }

    #[test]
    fn the_snapshot_file_is_the_newest_summary_of_the_year() {
        let (dir, db) = two_documents_year();
        close_2026(&db, dir.path(), 500).unwrap();
        reopen(&db, 2026, Source::Ui).unwrap();
        close_2026(&db, dir.path(), 600).unwrap();

        assert_eq!(
            snapshot_file(&db, dir.path(), 2026).unwrap(),
            dir.path().join("snapshots/2026-summary-2.pdf")
        );
    }

    fn save_notes(db: &Db, text: &str) {
        year_notes::save(db, 2026, text, 1, Source::Ui).unwrap();
    }

    fn page_text(bytes: &[u8]) -> String {
        Pdf::from_bytes(bytes)
            .unwrap()
            .text_pages()
            .unwrap()
            .iter()
            .map(|lines| lines.join("\n"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn closing_a_year_with_notes_keeps_them_as_a_pdf_and_stores_its_path() {
        let (dir, db) = two_documents_year();
        save_notes(&db, "# Todo\n\nBelege");

        close_2026(&db, dir.path(), 500).unwrap();

        assert_eq!(
            snapshots(&db)[0].notes_file.as_deref(),
            Some("snapshots/2026-notes.pdf")
        );
        let bytes = std::fs::read(dir.path().join("snapshots/2026-notes.pdf")).unwrap();
        assert_eq!(
            bytes,
            report::notes_pdf::pdf(2026, "# Todo\n\nBelege", &ReportOwner::default(), None)
        );
        let text = page_text(&bytes);
        assert!(text.contains("Notizen 2026"), "{text:?}");
        assert!(text.contains("Belege"), "{text:?}");
    }

    #[test]
    fn closing_a_year_without_notes_stores_none_and_writes_no_notes_file() {
        let (dir, db) = two_documents_year();

        close_2026(&db, dir.path(), 500).unwrap();

        assert_eq!(snapshots(&db)[0].notes_file, None);
        assert!(!dir.path().join("snapshots/2026-notes.pdf").exists());
    }

    #[test]
    fn the_snapshot_notes_are_the_newest_snapshots_pdf_or_none() {
        let (dir, db) = two_documents_year();
        assert_eq!(snapshot_notes(&db, dir.path(), 2026).unwrap(), None);

        save_notes(&db, "first");
        close_2026(&db, dir.path(), 500).unwrap();
        assert_eq!(
            snapshot_notes(&db, dir.path(), 2026).unwrap(),
            Some(dir.path().join("snapshots/2026-notes.pdf"))
        );
        assert_eq!(snapshot_notes(&db, dir.path(), 2025).unwrap(), None);

        reopen(&db, 2026, Source::Ui).unwrap();
        save_notes(&db, "");
        close_2026(&db, dir.path(), 600).unwrap();
        assert_eq!(snapshot_notes(&db, dir.path(), 2026).unwrap(), None);
    }

    #[test]
    fn notes_edited_after_a_reopen_are_kept_in_a_numbered_pdf_beside_the_first() {
        let (dir, db) = two_documents_year();
        save_notes(&db, "Erstfassung");
        close_2026(&db, dir.path(), 500).unwrap();
        reopen(&db, 2026, Source::Ui).unwrap();
        save_notes(&db, "Zweitfassung");

        close_2026(&db, dir.path(), 600).unwrap();

        let files: Vec<Option<String>> = snapshots(&db).into_iter().map(|s| s.notes_file).collect();
        assert_eq!(
            files,
            [
                Some("snapshots/2026-notes.pdf".to_string()),
                Some("snapshots/2026-notes-2.pdf".to_string())
            ]
        );
        let first = std::fs::read(dir.path().join("snapshots/2026-notes.pdf")).unwrap();
        let second = std::fs::read(dir.path().join("snapshots/2026-notes-2.pdf")).unwrap();
        assert!(page_text(&first).contains("Erstfassung"));
        assert!(page_text(&second).contains("Zweitfassung"));
        assert_eq!(
            snapshot_notes(&db, dir.path(), 2026).unwrap(),
            Some(dir.path().join("snapshots/2026-notes-2.pdf"))
        );
    }

    #[test]
    fn a_year_without_a_snapshot_has_no_snapshot_file() {
        let (dir, db) = two_documents_year();

        let err = snapshot_file(&db, dir.path(), 2026).unwrap_err();

        assert_eq!(
            err,
            AppError::NotFound("Tax year 2026 has no snapshot".into())
        );
    }
}

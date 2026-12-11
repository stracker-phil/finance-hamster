//! PDF previews by id (ADR 0018, ADR 0037): the page names a document, statement, payslip, other document or a
//! closed year's notes, Rust finds its file. The native view shows it over the page; the `pdf-page` URI scheme
//! serves its pages as PNG.

pub mod commands;
pub mod scheme;
pub mod sequence;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Deserialize;
use ts_rs::TS;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::lock::MutexExt;
use crate::tr;

/// The PDF the page shows next, found and checked off the main thread; only the newest one can be shown.
#[derive(Default)]
pub struct Prepared(Mutex<(u32, Option<PathBuf>)>);

impl Prepared {
    /// Keeps `path` and returns the token that shows it.
    pub fn put(&self, path: PathBuf) -> u32 {
        let mut slot = self.0.lock_unpoisoned();
        slot.0 = slot.0.wrapping_add(1);
        slot.1 = Some(path);
        slot.0
    }

    /// The path kept under `token`, once; None when a newer one replaced it.
    pub fn take(&self, token: u32) -> Option<PathBuf> {
        let mut slot = self.0.lock_unpoisoned();
        if slot.0 == token { slot.1.take() } else { None }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum SourceKind {
    Document,
    Statement,
    Payslip,
    Other,
    /// A closed year's notes as its snapshot kept them; the id is the year.
    YearNotes,
}

impl SourceKind {
    pub fn parse(text: &str) -> Option<SourceKind> {
        match text {
            "document" => Some(SourceKind::Document),
            "statement" => Some(SourceKind::Statement),
            "payslip" => Some(SourceKind::Payslip),
            "other" => Some(SourceKind::Other),
            "year_notes" => Some(SourceKind::YearNotes),
            _ => None,
        }
    }
}

/// A PDF the app keeps, named by what it belongs to; the page never sends paths.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PdfSource {
    pub kind: SourceKind,
    pub id: String,
}

/// The id of the debug build's sample document: a generated demo statement.
#[cfg(debug_assertions)]
pub const SAMPLE_ID: &str = "sample";

/// The file behind a source; only ids the app knows resolve.
pub fn resolve(db: &Db, config_dir: &Path, source: &PdfSource) -> AppResult<PathBuf> {
    #[cfg(debug_assertions)]
    if source.kind == SourceKind::Document && source.id == SAMPLE_ID {
        return sample(config_dir);
    }
    let file = match source.kind {
        SourceKind::Document => db
            .read(|c| crate::documents::store::document_by_id(c, &source.id))?
            .map(|d| d.file),
        SourceKind::Statement => db
            .read(|c| crate::statements::store::statement_by_id(c, &source.id))?
            .map(|s| s.file),
        SourceKind::Payslip => db
            .read(|c| crate::payslips::payslip(c, &source.id))?
            .and_then(|p| p.file),
        SourceKind::Other => db
            .read(|c| crate::others::other(c, &source.id))?
            .map(|o| o.file),
        SourceKind::YearNotes => {
            let Ok(year) = source.id.parse() else {
                return Err(missing(source));
            };
            return crate::year::close::snapshot_notes(db, config_dir, year)?
                .ok_or_else(|| missing(source));
        }
    };
    file.map(|f| config_dir.join(f))
        .ok_or_else(|| missing(source))
}

fn missing(source: &PdfSource) -> AppError {
    AppError::NotFound(tr!(
        "No PDF for {:?} {}",
        "Kein PDF für {:?} {}",
        source.kind,
        source.id
    ))
}

/// A file the preview can open: there and a PDF by its header, which PDFKit accepts within the first KiB.
pub fn check_pdf(path: &Path) -> AppResult<()> {
    use std::io::Read;
    let mut head = Vec::with_capacity(1024);
    let readable = std::fs::File::open(path)
        .and_then(|file| file.take(1024).read_to_end(&mut head))
        .is_ok();
    if readable && head.windows(4).any(|w| w == b"%PDF") {
        return Ok(());
    }
    Err(AppError::NotFound(tr!(
        "The PDF {} is missing or unreadable",
        "Das PDF {} fehlt oder ist nicht lesbar",
        path.file_name().unwrap_or_default().display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::pdf::Pdf;
    use crate::test_support::temp_config_dir;

    fn source(kind: SourceKind, id: &str) -> PdfSource {
        PdfSource {
            kind,
            id: id.into(),
        }
    }

    fn pdf_check_of(content: &[u8]) -> AppResult<()> {
        let dir = temp_config_dir();
        let path = dir.path().join("file.pdf");
        std::fs::write(&path, content).unwrap();
        check_pdf(&path)
    }

    fn with_marker_at(offset: usize) -> Vec<u8> {
        let mut bytes = vec![b' '; offset];
        bytes.extend_from_slice(b"%PDF-1.4");
        bytes
    }

    #[test]
    fn a_file_with_the_pdf_marker_within_the_first_kibibyte_passes_the_check() {
        for (offset, ok) in [
            (0, true),
            (500, true),
            (1020, true),
            (1021, false),
            (1100, false),
        ] {
            assert_eq!(
                pdf_check_of(&with_marker_at(offset)).is_ok(),
                ok,
                "marker at {offset}"
            );
        }
    }

    #[test]
    fn a_file_without_the_pdf_marker_or_a_missing_file_is_not_found() {
        let dir = temp_config_dir();

        assert!(matches!(
            pdf_check_of(b"plain text, no marker"),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            check_pdf(&dir.path().join("missing.pdf")),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn source_kinds_parse_from_their_path_names() {
        for (text, expected) in [
            ("document", Some(SourceKind::Document)),
            ("statement", Some(SourceKind::Statement)),
            ("payslip", Some(SourceKind::Payslip)),
            ("other", Some(SourceKind::Other)),
            ("year_notes", Some(SourceKind::YearNotes)),
            ("Other", None),
            ("year-notes", None),
            ("Document", None),
            ("", None),
        ] {
            assert_eq!(SourceKind::parse(text), expected, "{text}");
        }
    }

    #[test]
    fn unknown_ids_are_not_found() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        for source in [
            source(SourceKind::Document, "missing"),
            source(SourceKind::Statement, SAMPLE_ID),
        ] {
            assert!(
                matches!(
                    resolve(&db, dir.path(), &source),
                    Err(AppError::NotFound(_))
                ),
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_document_resolves_to_its_file_in_the_config_dir_by_id() {
        use crate::db::Source;
        use crate::documents::add::{self, AddInput};

        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        let pending = add::prepare(&db, b"%PDF demo".to_vec(), "invoice.pdf".into()).unwrap();
        let input = AddInput {
            token: "token-1".into(),
            vendor: "Pixelforge Ltd.".into(),
            item_key: None,
            line_id: None,
        };
        add::commit(&db, dir.path(), pending, &input, 1, Source::Ui).unwrap();
        let id = db.read(crate::documents::store::documents).unwrap()[0]
            .id
            .clone();

        assert_eq!(
            resolve(&db, dir.path(), &source(SourceKind::Document, &id)).unwrap(),
            dir.path().join("docs/inbox/invoice.pdf")
        );
    }

    #[test]
    fn a_statement_resolves_to_its_file_in_the_config_dir_by_id() {
        use crate::db::Source;
        use crate::statements::import;
        use crate::statements::import_tests::{october, open_with_accounts};

        let (dir, db) = open_with_accounts();
        let pending = import::prepare(&db, dir.path(), october().pdf()).unwrap();
        let (_, row) = import::commit(&db, dir.path(), pending, 1, Source::Import).unwrap();

        assert_eq!(
            resolve(&db, dir.path(), &source(SourceKind::Statement, &row.id)).unwrap(),
            dir.path().join(&row.file)
        );
    }

    #[test]
    fn a_document_id_is_not_found_as_a_statement() {
        use crate::db::Source;
        use crate::documents::add::{self, AddInput};

        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        let pending = add::prepare(&db, b"%PDF demo".to_vec(), "invoice.pdf".into()).unwrap();
        let input = AddInput {
            token: "token-1".into(),
            vendor: "Pixelforge Ltd.".into(),
            item_key: None,
            line_id: None,
        };
        add::commit(&db, dir.path(), pending, &input, 1, Source::Ui).unwrap();
        let id = db.read(crate::documents::store::documents).unwrap()[0]
            .id
            .clone();

        assert!(matches!(
            resolve(&db, dir.path(), &source(SourceKind::Statement, &id)),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn a_payslip_with_a_file_resolves_to_it_and_one_without_is_not_found() {
        use crate::payslips::edit;

        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        let (_, with_file) = edit::add(&db, dir.path(), 2026, 7, Some(b"%PDF demo"), 1).unwrap();
        let (_, without_file) = edit::add(&db, dir.path(), 2026, 8, None, 1).unwrap();

        assert_eq!(
            resolve(&db, dir.path(), &source(SourceKind::Payslip, &with_file)).unwrap(),
            dir.path().join("docs/2026/payslips/2026-07.pdf")
        );
        for id in [without_file.as_str(), "missing"] {
            assert!(
                matches!(
                    resolve(&db, dir.path(), &source(SourceKind::Payslip, id)),
                    Err(AppError::NotFound(_))
                ),
                "{id}"
            );
        }
    }

    #[test]
    fn an_other_document_resolves_to_its_file_and_an_unknown_id_is_not_found() {
        use crate::others::edit;

        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        let (_, id) = edit::add(&db, dir.path(), "Home Policy.pdf", b"%PDF demo", 1).unwrap();

        assert_eq!(
            resolve(&db, dir.path(), &source(SourceKind::Other, &id)).unwrap(),
            dir.path().join("docs/other/home-policy.pdf")
        );
        assert!(matches!(
            resolve(&db, dir.path(), &source(SourceKind::Other, "missing")),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn an_other_documents_id_is_not_found_as_a_payslip() {
        use crate::others::edit;

        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        let (_, id) = edit::add(&db, dir.path(), "Home Policy.pdf", b"%PDF demo", 1).unwrap();

        assert!(matches!(
            resolve(&db, dir.path(), &source(SourceKind::Payslip, &id)),
            Err(AppError::NotFound(_))
        ));
    }

    fn close_2026(db: &Db, dir: &Path) {
        crate::year::close::close(
            db,
            dir,
            2026,
            crate::settings::NumberFormat::DotDecimal,
            crate::date::DateOrder::DayFirst,
            chrono::NaiveDate::from_ymd_opt(2026, 11, 13).unwrap(),
            500,
            crate::db::Source::Ui,
        )
        .unwrap();
    }

    #[test]
    fn year_notes_resolve_to_the_notes_pdf_a_closed_year_kept() {
        let (dir, db) = crate::year::tests::open_year();
        crate::year::year_notes::save(&db, 2026, "Keep the receipts", 1, crate::db::Source::Ui)
            .unwrap();
        close_2026(&db, dir.path());

        assert_eq!(
            resolve(&db, dir.path(), &source(SourceKind::YearNotes, "2026")).unwrap(),
            dir.path().join("snapshots/2026-notes.pdf")
        );
    }

    #[test]
    fn year_notes_are_not_found_without_a_kept_pdf_or_for_a_year_that_is_no_number() {
        let (dir, db) = crate::year::tests::open_year();
        close_2026(&db, dir.path());

        for id in ["2026", "2031", "year", ""] {
            assert!(
                matches!(
                    resolve(&db, dir.path(), &source(SourceKind::YearNotes, id)),
                    Err(AppError::NotFound(_))
                ),
                "{id:?}"
            );
        }
    }

    #[test]
    fn a_prepared_path_is_taken_once_with_its_token() {
        let prepared = Prepared::default();
        let token = prepared.put(PathBuf::from("/demo/invoice.pdf"));

        assert_eq!(
            prepared.take(token),
            Some(PathBuf::from("/demo/invoice.pdf"))
        );
        assert_eq!(prepared.take(token), None);
    }

    #[test]
    fn a_newer_prepared_path_replaces_the_older_one() {
        let prepared = Prepared::default();
        let older = prepared.put(PathBuf::from("/demo/first.pdf"));
        let newer = prepared.put(PathBuf::from("/demo/second.pdf"));

        assert_ne!(older, newer);
        assert_eq!(prepared.take(older), None);
        assert_eq!(
            prepared.take(newer),
            Some(PathBuf::from("/demo/second.pdf"))
        );
    }

    #[test]
    fn a_token_that_was_never_issued_takes_nothing() {
        let prepared = Prepared::default();
        assert_eq!(prepared.take(7), None);

        let token = prepared.put(PathBuf::from("/demo/invoice.pdf"));
        assert_eq!(prepared.take(token.wrapping_add(1)), None);
        assert_eq!(
            prepared.take(token),
            Some(PathBuf::from("/demo/invoice.pdf"))
        );
    }

    #[test]
    fn the_sample_document_resolves_to_a_readable_pdf() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).expect("db");
        let path = resolve(&db, dir.path(), &source(SourceKind::Document, SAMPLE_ID))
            .expect("sample resolves");
        assert!(path.starts_with(dir.path()));
        assert!(path.exists());
        assert_eq!(Pdf::open(&path).expect("opens").page_count(), 1);
    }
}

/// The debug build's sample PDF, written once into the private config folder, where nothing else can plant it.
#[cfg(debug_assertions)]
fn sample(config_dir: &Path) -> AppResult<PathBuf> {
    let path = config_dir.join("debug-sample.pdf");
    if !path.exists() {
        let statement = crate::test_support::statements::demo_month(10, 2026, 10, 141_230);
        crate::store::json_file::write_private_file(&path, &statement.pdf())?;
    }
    Ok(path)
}

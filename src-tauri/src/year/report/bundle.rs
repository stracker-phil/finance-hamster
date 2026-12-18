//! The report with the PDFs behind it, for the tax office (ADR 0091, ADR 0099): the report, whose
//! detail table names each document's page, then each receipt in its number's order and the year's L16, and the other documents the owner set for
//! the year, by date; the export picks either group or both. Each document's first page is stamped with its
//! number and the document's note; a PDF that is gone gets a page saying so.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::details::{Appendix, AppendixDocument, NOTE_LINES};
use super::model::{ReceiptSource, Report};
use super::{Numbering, layout, notes_pdf};
use crate::db::Db;
use crate::documents::store as documents;
use crate::error::AppResult;
use crate::platform::pdf::write::{self, Font, Run, Sheet};
use crate::platform::pdf::{self, Footer, Label, Part, Pdf};
use crate::settings::ReportOwner;
use crate::year::year_notes;
use crate::{others, payslips};

/// What a bundle of the year would hold, for the export sheet.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct BundleContents {
    pub receipts: u32,
    /// PDFs the bundle can't find or read; each gets a page saying so.
    pub missing: u32,
    pub payslip: bool,
    pub others: u32,
    /// The year has notes.
    pub notes: bool,
}

/// What the export adds to the report; the report itself always comes first.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct BundleParts {
    /// The receipts behind the Kennzahlen and the year's L16.
    pub receipts: bool,
    /// The other documents set for the year.
    pub others: bool,
    /// The year's notes: above their first rule on the cover, the rest last (ADR 0100, ADR 0103).
    #[serde(default)]
    pub notes: bool,
}

impl BundleParts {
    pub fn any(self) -> bool {
        self.receipts || self.others || self.notes
    }
}

/// One document of the appendix.
struct Item {
    /// As a placeholder page heads it, `B3 · KZ 720 · Rechnung Buchhandlung`.
    label: String,
    listed: Listed,
    /// As its first page is labelled, `B3 · KZ 720`.
    stamp: String,
    /// Relative to the data folder.
    file: Option<String>,
    note: Option<String>,
}

/// How the detail table lists an item.
enum Listed {
    /// Under the rows it proves.
    Receipt(u32),
    /// Under Weitere Dokumente.
    Document {
        code: String,
        date: String,
        title: String,
    },
}

impl Item {
    fn page_label(&self, footer: Footer) -> Label {
        Label {
            stamp: self.stamp.clone(),
            note: self
                .note
                .as_deref()
                .map_or_else(Vec::new, |note| pdf::wrap_note(note, NOTE_LINES)),
            footer: Some(footer),
        }
    }
}

fn items(db: &Db, report: &Report, parts: BundleParts) -> AppResult<Vec<Item>> {
    let mut items = Vec::new();
    if parts.receipts {
        receipt_items(db, report, &mut items)?;
    }
    if parts.others {
        other_items(db, report, &mut items)?;
    }
    Ok(items)
}

fn receipt_items(db: &Db, report: &Report, items: &mut Vec<Item>) -> AppResult<()> {
    for r in &report.receipts {
        let file = match &r.source {
            ReceiptSource::Document(id) => db
                .read(|c| documents::document_by_id(c, id))?
                .map(|d| d.file),
            ReceiptSource::Evidence(file) => Some(file.clone()),
        };
        let stamp = format!("B{} · KZ {}", r.number, r.kz);
        items.push(Item {
            label: format!("{stamp} · {}", r.title),
            listed: Listed::Receipt(r.number),
            stamp,
            file,
            note: r.note.clone(),
        });
    }
    if let Some(l16) = db.read(|c| payslips::annual(c, report.year))?
        && l16.file.is_some()
    {
        let title = format!("Lohnzettel (L16) {}", report.year);
        items.push(Item {
            listed: Listed::Document {
                code: "L16".to_string(),
                date: String::new(),
                title: title.clone(),
            },
            label: title,
            stamp: format!("L16 {}", report.year),
            file: l16.file,
            note: None,
        });
    }
    Ok(())
}

fn other_items(db: &Db, report: &Report, items: &mut Vec<Item>) -> AppResult<()> {
    let mut attached: Vec<_> = db
        .read(others::others)?
        .into_iter()
        .filter(|o| o.export_year == Some(report.year))
        .collect();
    // Oldest first, as the events happened; those without a date last.
    attached.sort_by(|a, b| {
        (a.date.is_none(), &a.date, a.created_at).cmp(&(b.date.is_none(), &b.date, b.created_at))
    });
    for (i, other) in attached.into_iter().enumerate() {
        let code = format!("A{}", i + 1);
        items.push(Item {
            label: format!("{code} · {}", other.title),
            stamp: format!("{code} · Anlage"),
            listed: Listed::Document {
                code,
                date: other
                    .date
                    .as_deref()
                    .and_then(crate::date::parse)
                    .map_or_else(String::new, layout::day),
                title: other.title,
            },
            file: Some(other.file),
            note: (!other.note.is_empty()).then_some(other.note),
        });
    }
    Ok(())
}

/// The item's PDF, or None when it is gone or unreadable.
fn read(config_dir: &Path, item: &Item) -> Option<Vec<u8>> {
    let bytes = std::fs::read(config_dir.join(item.file.as_ref()?)).ok()?;
    Pdf::count_of(&bytes)
        .is_some_and(|n| n > 0)
        .then_some(bytes)
}

pub fn contents(db: &Db, config_dir: &Path, report: &Report) -> AppResult<BundleContents> {
    let all = BundleParts {
        receipts: true,
        others: true,
        notes: true,
    };
    let items = items(db, report, all)?;
    let year = report.year;
    let others = db
        .read(others::others)?
        .iter()
        .filter(|o| o.export_year == Some(year))
        .count() as u32;
    Ok(BundleContents {
        receipts: report.receipts.len() as u32,
        missing: items
            .iter()
            .filter(|i| read(config_dir, i).is_none())
            .count() as u32,
        payslip: db
            .read(|c| payslips::annual(c, year))?
            .is_some_and(|p| p.file.is_some()),
        others,
        notes: !year_notes::is_blank(&year_notes::text(db, year)?),
    })
}

/// The year's notes split at their first rule (ADR 0103): (cover, rest), each None when blank.
fn notes(db: &Db, year: i32) -> AppResult<(Option<String>, Option<String>)> {
    let text = year_notes::text(db, year)?;
    let (cover, rest) = notes_pdf::split(&text);
    Ok((
        (!year_notes::is_blank(cover)).then(|| cover.to_string()),
        (!year_notes::is_blank(rest)).then(|| rest.to_string()),
    ))
}

/// A page in place of a PDF that is gone.
fn placeholder(item: &Item) -> Vec<u8> {
    let top = write::A4_HEIGHT - 80.0;
    let run = |y: f32, size: f32, font: Font, text: &str| Run {
        x: 50.0,
        y,
        size,
        font,
        text: text.to_string(),
    };
    write::write_sheets(&[Sheet {
        runs: vec![
            run(top, 14.0, Font::HelveticaBold, &item.label),
            run(
                top - 24.0,
                10.0,
                Font::Helvetica,
                "Die PDF-Datei fehlt im Datenordner oder ist nicht lesbar.",
            ),
        ],
        ..Sheet::default()
    }])
}

/// The items as the detail table lists them, each on its page of `first_pages` (0 while unknown).
fn appendix_of(items: &[Item], first_pages: &[usize]) -> Appendix {
    let mut appendix = Appendix::default();
    for (i, item) in items.iter().enumerate() {
        let first_page = first_pages.get(i).copied().unwrap_or(0);
        match &item.listed {
            Listed::Receipt(number) => {
                appendix.receipts.insert(*number, first_page);
            }
            Listed::Document { code, date, title } => appendix.documents.push(AppendixDocument {
                code: code.clone(),
                date: date.clone(),
                title: title.clone(),
                note: item.note.clone(),
                first_page,
            }),
        }
    }
    appendix
}

/// The report followed by the parts `asked` for, every page footed (ADR 0110).
pub fn pdf(
    db: &Db,
    config_dir: &Path,
    report: &Report,
    owner: &ReportOwner,
    asked: BundleParts,
) -> AppResult<Vec<u8>> {
    let items = items(db, report, asked)?;
    let (cover_notes, last_notes) = if asked.notes {
        notes(db, report.year)?
    } else {
        (None, None)
    };
    let documents: Vec<Vec<u8>> = items
        .iter()
        .map(|item| read(config_dir, item).unwrap_or_else(|| placeholder(item)))
        .collect();
    // The page numbers don't change how the table breaks, so a draft with none gives the report's length.
    let draft = appendix_of(&items, &[]);
    let report_pages =
        layout::pages(report, owner, Some(&draft), cover_notes.as_deref(), None).len();
    let mut first_pages = Vec::with_capacity(items.len());
    let mut next = report_pages + 1;
    for bytes in &documents {
        first_pages.push(next);
        next += Pdf::count_of(bytes).unwrap_or(1);
    }
    // The notes' page count doesn't depend on the numbers in their footers.
    let notes_pages = last_notes.as_ref().map_or(0, |rest| {
        Pdf::count_of(&notes_pdf::pdf(report.year, rest, owner, None)).unwrap_or(1)
    });
    let total = next - 1 + notes_pages;
    let appendix = (!items.is_empty()).then(|| appendix_of(&items, &first_pages));
    let mut parts = vec![Part {
        bytes: write::write_sheets(&layout::pages(
            report,
            owner,
            appendix.as_ref(),
            cover_notes.as_deref(),
            Some(total),
        )),
        label: None,
    }];
    let fields: Vec<(String, String)> = owner
        .footer_fields()
        .into_iter()
        .map(|(label, value)| (label.to_string(), value.to_string()))
        .collect();
    parts.extend(
        items
            .iter()
            .zip(documents)
            .zip(&first_pages)
            .map(|((item, bytes), first)| Part {
                bytes,
                label: Some(item.page_label(Footer {
                    fields: fields.clone(),
                    first: *first,
                    total,
                })),
            }),
    );
    if let Some(rest) = last_notes {
        let numbering = Numbering { first: next, total };
        parts.push(Part {
            bytes: notes_pdf::pdf(report.year, &rest, owner, Some(numbering)),
            label: None,
        });
    }
    pdf::bundle(&parts)
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::others::edit::{self as other_edit, OtherEdit};
    use crate::payslips::{ANNUAL, PAYSLIPS, PayslipRow};
    use crate::platform::pdf::write::Page;
    use crate::year::close;
    use crate::year::report::{Made, build};
    use crate::year::tests::{add_document, insert, open_year};

    const MISSING_NOTE: &str = "Die PDF-Datei fehlt im Datenordner oder ist nicht lesbar.";

    const ALL: BundleParts = BundleParts {
        receipts: true,
        others: true,
        notes: false,
    };

    /// The bundle's PDF; `None` names nobody.
    fn pdf(
        db: &Db,
        config_dir: &Path,
        report: &Report,
        owner: Option<&ReportOwner>,
        asked: BundleParts,
    ) -> AppResult<Vec<u8>> {
        super::pdf(
            db,
            config_dir,
            report,
            &owner.cloned().unwrap_or_default(),
            asked,
        )
    }

    fn max_muster() -> ReportOwner {
        ReportOwner {
            name: "Max Muster".into(),
            tax_number: String::new(),
            sv_number: "1234 010180".into(),
        }
    }

    fn pdf_of(text: &str, pages: usize) -> Vec<u8> {
        let pages: Vec<Page> = (1..=pages)
            .map(|n| {
                vec![Run {
                    x: 50.0,
                    y: 700.0,
                    size: 12.0,
                    font: Font::Courier,
                    text: format!("{text} {n}"),
                }]
            })
            .collect();
        write::write(&pages)
    }

    fn put(dir: &TempDir, file: &str, bytes: &[u8]) {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn pages_of(bytes: &[u8]) -> Vec<String> {
        Pdf::from_bytes(bytes)
            .unwrap()
            .text_pages()
            .unwrap()
            .into_iter()
            .map(|lines| lines.join("\n"))
            .collect()
    }

    /// Whether `page` holds `text`, ignoring all whitespace: redrawn pages extract with irregular spacing.
    fn has_text(page: &str, text: &str) -> bool {
        let squash = |s: &str| s.split_whitespace().collect::<String>();
        squash(page).contains(&squash(text))
    }

    fn has_words(page: &str, words: &str) -> bool {
        let found: Vec<&str> = page.split_whitespace().collect();
        words.split_whitespace().all(|w| found.contains(&w))
    }

    /// The page number the detail table row with the word `code` (`B1`, `A2`, `L16`) ends in.
    fn first_page_of(details: &str, code: &str) -> String {
        details
            .lines()
            .find(|l| l.split_whitespace().any(|w| w == code))
            .unwrap_or_else(|| panic!("no table row {code}: {details:?}"))
            .split_whitespace()
            .last()
            .unwrap()
            .to_string()
    }

    fn report_of(db: &Db) -> Report {
        let made = Made::Exported(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
        build(db, 2026, made).unwrap()
    }

    /// Books (B1) and a phone (B2), their PDFs not yet in the data folder.
    fn year_with_two_documents() -> (TempDir, Db) {
        let (dir, db) = open_year();
        for (id, item, date, cents, share) in [
            ("doc-a", "books", "2026-10-14", 4_690, 100),
            ("doc-b", "phone", "2026-11-02", 12_000, 60),
        ] {
            add_document(&db, id, |d| {
                d.item_key = Some(item.into());
                d.pay_date = Some(date.into());
                d.paid_cents = Some(cents);
                d.work_share = share;
            });
        }
        (dir, db)
    }

    fn put_documents(dir: &TempDir) {
        put(dir, "docs/inbox/doc-a.pdf", &pdf_of("Rechnung A", 2));
        put(dir, "docs/inbox/doc-b.pdf", &pdf_of("Rechnung B", 1));
    }

    fn annual_payslip(db: &Db, file: Option<&str>) {
        insert(
            db,
            PAYSLIPS,
            &PayslipRow {
                id: "l16-2026".into(),
                year: 2026,
                month: ANNUAL,
                file: file.map(String::from),
                file_hash: file.map(|_| "l16-hash".to_string()),
                gross: None,
                social: None,
                tax: None,
                net: None,
                payout: None,
                home_office_days: None,
                note: String::new(),
                created_at: 1,
            },
        );
    }

    fn attach(db: &Db, dir: &TempDir, name: &str, year: Option<i32>, created: i64) -> String {
        let (_, id) = other_edit::add(
            db,
            dir.path(),
            &format!("{name}.pdf"),
            &pdf_of(name, 1),
            created,
        )
        .unwrap();
        if year.is_some() {
            other_edit::edit(db, &id, &OtherEdit::ExportYear { year }).unwrap();
        }
        id
    }

    fn dated(db: &Db, id: &str, day: &str) {
        let change = OtherEdit::Date { value: day.into() };
        other_edit::edit(db, id, &change).unwrap();
    }

    #[test]
    fn the_bundle_holds_the_report_with_its_page_numbers_and_every_document_in_order() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        attach(&db, &dir, "Brief", Some(2026), 1);
        attach(&db, &dir, "Altbrief", Some(2025), 2);
        attach(&db, &dir, "Handbuch", None, 3);

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 7);
        assert!(
            has_words(&pages[0], "Arbeitnehmerveranlagung 2026"),
            "{:?}",
            pages[0]
        );
        let details = &pages[1];
        assert!(details.contains("Einzelaufstellung"), "{details:?}");
        assert!(details.contains("Weitere Dokumente"), "{details:?}");
        assert!(has_words(details, "2 von 7"), "{details:?}");
        assert!(!details.contains("Anhang"), "{details:?}");
        for (code, first_page) in [("B1", "3"), ("B2", "5"), ("L16", "6"), ("A1", "7")] {
            assert_eq!(first_page_of(details, code), first_page, "{code}");
        }
        for (page, expected) in [
            (2, "Rechnung A 1"),
            (3, "Rechnung A 2"),
            (4, "Rechnung B 1"),
            (5, "Lohnzettel 1"),
            (6, "Brief 1"),
        ] {
            assert!(
                has_text(&pages[page], expected),
                "{expected}: {:?}",
                pages[page]
            );
        }
        let everything = pages.join("\n");
        assert!(!everything.contains("Altbrief"), "{everything:?}");
        assert!(!everything.contains("Handbuch"), "{everything:?}");
    }

    /// Two receipts (4 pages), the L16 and one other document for 2026.
    fn year_with_every_kind() -> (TempDir, Db) {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        attach(&db, &dir, "Brief", Some(2026), 1);
        (dir, db)
    }

    #[test]
    fn with_only_receipts_the_receipts_and_the_payslip_are_appended_and_the_others_left_out() {
        let (dir, db) = year_with_every_kind();
        let parts = BundleParts {
            receipts: true,
            others: false,
            notes: false,
        };

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, parts).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 6);
        let details = &pages[1];
        for (code, first_page) in [("B1", "3"), ("B2", "5"), ("L16", "6")] {
            assert_eq!(first_page_of(details, code), first_page, "{code}");
        }
        assert!(!details.contains("A1"), "{details:?}");
        assert!(has_text(&pages[2], "Rechnung A 1"), "{:?}", pages[2]);
        assert!(has_text(&pages[5], "Lohnzettel 1"), "{:?}", pages[5]);
        assert!(!pages.join("\n").contains("Brief"));
    }

    #[test]
    fn with_only_others_the_other_documents_are_appended_without_receipts_or_payslip() {
        let (dir, db) = year_with_every_kind();
        let parts = BundleParts {
            receipts: false,
            others: true,
            notes: false,
        };

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, parts).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 3);
        let details = &pages[1];
        assert_eq!(first_page_of(details, "A1"), "3");
        assert_eq!(first_page_of(details, "B1"), "–");
        assert_eq!(first_page_of(details, "B2"), "–");
        assert!(!details.contains("Lohnzettel"), "{details:?}");
        assert!(has_text(&pages[2], "Brief 1"), "{:?}", pages[2]);
        let everything = pages.join("\n");
        assert!(!everything.contains("Rechnung"), "{everything:?}");
        assert!(!everything.contains("Lohnzettel 1"), "{everything:?}");
    }

    #[test]
    fn with_neither_part_the_output_is_the_report_alone() {
        let (dir, db) = year_with_every_kind();
        let report = report_of(&db);

        let bytes = pdf(&db, dir.path(), &report, None, BundleParts::default()).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 2);
        let everything = pages.join("\n");
        assert!(!everything.contains("Weitere Dokumente"), "{everything:?}");
        assert_eq!(pages[1].matches("Seite").count(), 0, "{:?}", pages[1]);
        assert!(!everything.contains("Rechnung"), "{everything:?}");
        assert!(!everything.contains("Brief"), "{everything:?}");
    }

    #[test]
    fn any_is_true_when_receipts_others_or_notes_are_picked() {
        for (receipts, others, notes, expected) in [
            (false, false, false, false),
            (true, false, false, true),
            (false, true, false, true),
            (false, false, true, true),
            (true, true, true, true),
        ] {
            let parts = BundleParts {
                receipts,
                others,
                notes,
            };
            assert_eq!(
                parts.any(),
                expected,
                "receipts {receipts}, others {others}, notes {notes}"
            );
        }
    }

    #[test]
    fn parts_deserialize_from_camel_case_names() {
        let parts: BundleParts =
            serde_json::from_value(json!({ "receipts": true, "others": false, "notes": true }))
                .unwrap();

        assert_eq!(
            parts,
            BundleParts {
                receipts: true,
                others: false,
                notes: true
            }
        );
    }

    #[test]
    fn parts_without_a_notes_field_leave_the_notes_out() {
        let parts: BundleParts =
            serde_json::from_value(json!({ "receipts": true, "others": true })).unwrap();

        assert_eq!(parts, ALL);
    }

    #[test]
    fn contents_counts_the_receipts_the_payslip_and_the_others_of_the_year() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        attach(&db, &dir, "Brief", Some(2026), 1);
        attach(&db, &dir, "Notiz", Some(2026), 2);
        attach(&db, &dir, "Altbrief", Some(2025), 3);
        attach(&db, &dir, "Handbuch", None, 4);

        let contents = contents(&db, dir.path(), &report_of(&db)).unwrap();

        assert_eq!(
            contents,
            BundleContents {
                receipts: 2,
                missing: 0,
                payslip: true,
                others: 2,
                notes: false,
            }
        );
    }

    #[test]
    fn contents_serializes_with_camel_case_names() {
        let contents = BundleContents {
            receipts: 3,
            missing: 1,
            payslip: true,
            others: 2,
            notes: true,
        };

        assert_eq!(
            serde_json::to_value(&contents).unwrap(),
            json!({ "receipts": 3, "missing": 1, "payslip": true, "others": 2, "notes": true })
        );
    }

    #[test]
    fn a_pdf_that_is_gone_or_unreadable_gets_a_placeholder_page_and_counts_as_missing() {
        let (dir, db) = year_with_two_documents();
        put(&dir, "docs/inbox/doc-b.pdf", b"this is not a pdf");
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 2));
        let report = report_of(&db);

        let counted = contents(&db, dir.path(), &report).unwrap();
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, ALL).unwrap());

        assert_eq!(
            counted,
            BundleContents {
                receipts: 2,
                missing: 2,
                payslip: true,
                others: 0,
                notes: false,
            }
        );
        assert_eq!(pages.len(), 6);
        for (page, label) in [(2, "B1 · KZ 720 · doc-a"), (3, "B2 · KZ 721 · doc-b")] {
            assert!(has_words(&pages[page], MISSING_NOTE), "{:?}", pages[page]);
            assert!(has_words(&pages[page], label), "{label}: {:?}", pages[page]);
        }
        assert!(has_text(&pages[4], "Lohnzettel 1"), "{:?}", pages[4]);
        for (code, first_page) in [("B1", "3"), ("B2", "4"), ("L16", "5")] {
            assert_eq!(first_page_of(&pages[1], code), first_page, "{code}");
        }
    }

    #[test]
    fn a_payslip_whose_file_is_gone_counts_as_missing() {
        let (dir, db) = open_year();
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));

        let counted = contents(&db, dir.path(), &report_of(&db)).unwrap();

        assert_eq!(
            counted,
            BundleContents {
                receipts: 0,
                missing: 1,
                payslip: true,
                others: 0,
                notes: false,
            }
        );
    }

    #[test]
    fn without_anything_to_append_or_list_the_report_is_the_cover_alone() {
        let (dir, db) = open_year();
        let report = report_of(&db);

        let counted = contents(&db, dir.path(), &report).unwrap();
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, ALL).unwrap());

        assert_eq!(
            counted,
            BundleContents {
                receipts: 0,
                missing: 0,
                payslip: false,
                others: 0,
                notes: false,
            }
        );
        assert_eq!(pages.len(), 1);
        assert!(has_words(&pages[0], "1 von 1"), "{:?}", pages[0]);
        assert!(!pages[0].contains("Einzelaufstellung"), "{:?}", pages[0]);
    }

    #[test]
    fn an_annual_payslip_typed_without_its_pdf_is_left_out() {
        let (dir, db) = open_year();
        annual_payslip(&db, None);
        let report = report_of(&db);

        let counted = contents(&db, dir.path(), &report).unwrap();
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, ALL).unwrap());

        assert!(!counted.payslip);
        assert_eq!(counted.missing, 0);
        assert!(!pages.join("\n").contains("Weitere Dokumente"), "{pages:?}");
    }

    fn noted(db: &Db, id: &str, text: &str) {
        let change = OtherEdit::Note { text: text.into() };
        other_edit::edit(db, id, &change).unwrap();
    }

    #[test]
    fn other_documents_of_the_year_are_numbered_oldest_date_first_and_undated_last() {
        let (dir, db) = open_year();
        attach(&db, &dir, "Mappe", Some(2026), 1);
        let notice = attach(&db, &dir, "Notiz", Some(2026), 2);
        dated(&db, &notice, "2026-09-01");
        let letter = attach(&db, &dir, "Brief", Some(2026), 3);
        dated(&db, &letter, "2026-05-01");
        let tied = attach(&db, &dir, "Zusatz", Some(2026), 4);
        dated(&db, &tied, "2026-09-01");

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert_eq!(pages.len(), 6);
        for (code, title, first_page) in [
            ("A1", "Brief", "3"),
            ("A2", "Notiz", "4"),
            ("A3", "Zusatz", "5"),
            ("A4", "Mappe", "6"),
        ] {
            assert_eq!(first_page_of(&pages[1], code), first_page, "{code}");
            let row = pages[1].lines().find(|l| l.contains(title)).unwrap();
            assert!(has_words(row, code), "{title}: {row:?}");
        }
        for (page, expected) in [
            (2, "Brief 1"),
            (3, "Notiz 1"),
            (4, "Zusatz 1"),
            (5, "Mappe 1"),
        ] {
            assert!(
                has_text(&pages[page], expected),
                "{expected}: {:?}",
                pages[page]
            );
        }
    }

    #[test]
    fn an_other_documents_note_is_listed_under_it_in_the_table() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        let letter = attach(&db, &dir, "Brief", Some(2026), 1);
        noted(&db, &letter, "Quittung\nStromrechnung");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let pages = pages_of(&bytes);
        let details = &pages[1];
        let at = |text: &str| {
            details
                .find(text)
                .unwrap_or_else(|| panic!("{text}: {details:?}"))
        };
        assert!(at("Brief") < at("Quittung"), "{details:?}");
        assert!(at("Quittung") < at("Stromrechnung"), "{details:?}");
        assert_eq!(details.matches("Quittung").count(), 1, "{details:?}");
    }

    #[test]
    fn receipts_and_the_payslip_have_no_note_lines_in_the_table_or_on_their_pages() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        let letter = attach(&db, &dir, "Brief", Some(2026), 1);
        noted(&db, &letter, "Quittung");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let details = pages_of(&bytes).remove(1);
        let rows: Vec<&str> = details
            .lines()
            .skip_while(|l| !l.contains("Lohnzettel (L16) 2026"))
            .take(3)
            .collect();
        assert!(rows[0].contains("Lohnzettel (L16) 2026"), "{rows:?}");
        assert!(rows[1].contains("Brief"), "{rows:?}");
        assert!(rows[2].contains("Quittung"), "{rows:?}");
        assert_eq!(details.matches("Quittung").count(), 1, "{details:?}");
    }

    #[test]
    fn an_other_documents_note_is_drawn_into_its_own_page_only() {
        let (dir, db) = open_year();
        let letter = attach(&db, &dir, "Brief", Some(2026), 1);
        attach(&db, &dir, "Zettel", Some(2026), 2);
        noted(&db, &letter, "Quittung");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 4);
        let with_note: Vec<usize> = (2..4)
            .filter(|i| has_words(&pages[*i], "Quittung"))
            .collect();
        assert_eq!(with_note.len(), 1, "{pages:?}");
        assert!(
            has_text(&pages[with_note[0]], "Brief 1"),
            "{:?}",
            pages[with_note[0]]
        );
    }

    /// The two documents of `year_with_two_documents`, the first (B1) carrying `note`.
    fn year_with_noted_first_receipt(note: &str) -> (TempDir, Db) {
        let (dir, db) = open_year();
        for (id, item, date, cents, share, note) in [
            ("doc-a", "books", "2026-10-14", 4_690, 100, note),
            ("doc-b", "phone", "2026-11-02", 12_000, 60, ""),
        ] {
            add_document(&db, id, |d| {
                d.item_key = Some(item.into());
                d.pay_date = Some(date.into());
                d.paid_cents = Some(cents);
                d.work_share = share;
                d.note = note.into();
            });
        }
        put_documents(&dir);
        (dir, db)
    }

    #[test]
    fn a_receipts_note_is_taken_from_its_document_and_an_empty_note_is_none() {
        let (_dir, db) = year_with_noted_first_receipt("Seminar\nTeilnahme");

        let notes: Vec<Option<String>> = report_of(&db)
            .receipts
            .into_iter()
            .map(|r| r.note)
            .collect();

        assert_eq!(notes, vec![Some("Seminar\nTeilnahme".to_string()), None]);
    }

    #[test]
    fn a_receipts_note_is_listed_under_its_row_in_the_table() {
        let (dir, db) = year_with_noted_first_receipt("Seminar\nTeilnahme");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let details = pages_of(&bytes).remove(1);
        let lines: Vec<&str> = details.lines().collect();
        let row = lines
            .iter()
            .position(|l| has_words(l, "B1"))
            .unwrap_or_else(|| panic!("{details:?}"));
        assert!(lines[row + 1].contains("Seminar"), "{details:?}");
        assert!(lines[row + 2].contains("Teilnahme"), "{details:?}");
        assert_eq!(details.matches("Seminar").count(), 1, "{details:?}");
    }

    #[test]
    fn a_receipts_note_is_drawn_into_its_own_first_page_only() {
        let (dir, db) = year_with_noted_first_receipt("Seminarbeleg");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 5);
        let with_note: Vec<usize> = (2..5)
            .filter(|i| has_words(&pages[*i], "Seminarbeleg"))
            .collect();
        assert_eq!(with_note, vec![2], "{pages:?}");
        assert!(has_text(&pages[2], "Rechnung A 1"), "{:?}", pages[2]);
    }

    #[test]
    fn a_very_long_receipt_note_is_capped_at_six_lines_in_the_table() {
        let note = (1..=10)
            .map(|n| format!("Zeile {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (dir, db) = year_with_noted_first_receipt(&note);

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let details = pages_of(&bytes).remove(1);
        assert_eq!(details.matches("Zeile").count(), 6, "{details:?}");
        assert!(details.contains("Zeile 6 …"), "{details:?}");
        assert!(!details.contains("Zeile 7"), "{details:?}");
    }

    #[test]
    fn a_document_without_a_note_takes_one_table_line() {
        let (dir, db) = open_year();
        attach(&db, &dir, "Brief", Some(2026), 1);

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let details = pages_of(&bytes).remove(1);
        assert_eq!(details.lines().filter(|l| l.contains("Brief")).count(), 1);
    }

    #[test]
    fn notes_that_push_the_table_to_a_second_page_shift_every_first_page() {
        let pages_for = |count: i64| {
            let (dir, db) = open_year();
            let note = "Zeile 1\nZeile 2\nZeile 3\nZeile 4\nZeile 5\nZeile 6";
            for n in 1..=count {
                let id = attach(&db, &dir, &format!("Anlage {n}"), Some(2026), n);
                noted(&db, &id, note);
            }
            pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap())
        };
        let overflow = (2..=40)
            .find(|&count| {
                pages_for(count)
                    .get(2)
                    .is_some_and(|page| page.contains("Fortsetzung"))
            })
            .expect("a count of documents that overflows the table");
        let last_fit = overflow - 1;

        let pages = pages_for(overflow);

        assert_eq!(pages.len() as i64, 3 + overflow);
        assert!(!pages[1].contains("Fortsetzung"), "{:?}", pages[1]);
        assert!(
            has_words(&pages[2], "Weitere Dokumente (Fortsetzung)"),
            "{:?}",
            pages[2]
        );
        assert!(
            pages[1].contains(&format!("Anlage {last_fit}")),
            "{:?}",
            pages[1]
        );
        assert!(
            !pages[1].contains(&format!("Anlage {overflow}")),
            "{:?}",
            pages[1]
        );
        for (page, number) in [(1, 1), (1, last_fit), (2, overflow)] {
            let code = format!("A{number}");
            assert_eq!(
                first_page_of(&pages[page], &code),
                (3 + number).to_string(),
                "{code}"
            );
        }
        for (page, expected) in [
            (3, "Anlage 1 1".to_string()),
            (2 + last_fit as usize, format!("Anlage {last_fit} 1")),
            (2 + overflow as usize, format!("Anlage {overflow} 1")),
        ] {
            assert!(
                has_text(&pages[page], &expected),
                "{expected}: {:?}",
                pages[page]
            );
        }
    }

    const NOTES_ONLY: BundleParts = BundleParts {
        receipts: false,
        others: false,
        notes: true,
    };

    fn write_notes(db: &Db, text: &str) {
        year_notes::save(db, 2026, text, 1, crate::db::Source::Ui).unwrap();
    }

    fn close_2026(db: &Db, dir: &TempDir) {
        close::close(
            db,
            dir.path(),
            2026,
            crate::settings::NumberFormat::DotDecimal,
            crate::date::DateOrder::DayFirst,
            NaiveDate::from_ymd_opt(2026, 11, 13).unwrap(),
            500,
            crate::db::Source::Ui,
        )
        .unwrap();
    }

    #[test]
    fn contents_reports_notes_only_when_the_year_has_some() {
        let (dir, db) = open_year();
        let report = report_of(&db);
        assert!(!contents(&db, dir.path(), &report).unwrap().notes);

        write_notes(&db, "Vermieter");
        assert!(contents(&db, dir.path(), &report).unwrap().notes);

        write_notes(&db, "  ");
        assert!(!contents(&db, dir.path(), &report).unwrap().notes);
    }

    const SPLIT_NOTES: &str = "Vermieter\n\n---\n\nSVS-Nachzahlung 1.234,56";

    #[test]
    fn the_part_below_the_rule_comes_last_after_the_receipts_and_the_other_documents() {
        let (dir, db) = year_with_every_kind();
        write_notes(&db, SPLIT_NOTES);
        let parts = BundleParts { notes: true, ..ALL };

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, parts).unwrap());

        assert_eq!(pages.len(), 8);
        assert!(has_text(&pages[6], "Brief 1"), "{:?}", pages[6]);
        assert!(pages[7].contains("Notizen 2026"), "{:?}", pages[7]);
        assert!(
            has_words(&pages[7], "SVS-Nachzahlung 1.234,56"),
            "{:?}",
            pages[7]
        );
        assert!(!has_words(&pages[7], "Vermieter"), "{:?}", pages[7]);
        assert!(has_words(&pages[0], "Vermieter"), "{:?}", pages[0]);
        assert!(!pages[..7].join("\n").contains("SVS-Nachzahlung"));
    }

    #[test]
    fn the_part_above_the_rule_goes_on_the_cover_and_only_the_rest_gets_notes_pages() {
        let (dir, db) = open_year();
        write_notes(&db, SPLIT_NOTES);
        let report = report_of(&db);

        let alone = pages_of(&pdf(&db, dir.path(), &report, None, BundleParts::default()).unwrap());
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap());

        assert_eq!(pages.len(), alone.len() + 1);
        let (cover, last) = (&pages[0], pages.last().unwrap());
        assert!(has_words(cover, "Vermieter"), "{cover:?}");
        assert!(!cover.contains("SVS-Nachzahlung"), "{cover:?}");
        assert!(last.contains("Notizen 2026"), "{last:?}");
        assert!(has_words(last, "SVS-Nachzahlung 1.234,56"), "{last:?}");
        assert!(!last.contains("Vermieter"), "{last:?}");
    }

    #[test]
    fn notes_without_a_rule_are_all_on_the_cover_and_get_no_notes_pages() {
        let (dir, db) = open_year();
        write_notes(&db, "Vermieter meldet SVS-Nachzahlung");
        let report = report_of(&db);

        let alone = pages_of(&pdf(&db, dir.path(), &report, None, BundleParts::default()).unwrap());
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap());

        assert_eq!(pages.len(), alone.len());
        assert!(
            has_words(&pages[0], "Vermieter meldet SVS-Nachzahlung"),
            "{:?}",
            pages[0]
        );
        assert!(!pages.join("\n").contains("Notizen 2026"), "{pages:?}");
    }

    #[test]
    fn a_rule_on_the_first_line_leaves_the_cover_alone_and_puts_everything_on_the_last_pages() {
        let (dir, db) = open_year();
        write_notes(&db, "---\n\nSVS-Nachzahlung 1.234,56");
        let report = report_of(&db);

        let alone = pages_of(&pdf(&db, dir.path(), &report, None, BundleParts::default()).unwrap());
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap());

        assert_eq!(pages.len(), alone.len() + 1);
        let without_mark = |page: &str| page.trim_end().rsplit_once(' ').unwrap().0.to_string();
        assert_eq!(without_mark(&pages[0]), without_mark(&alone[0]));
        assert!(has_words(&pages[0], "1 von 2"), "{:?}", pages[0]);
        assert!(has_words(&alone[0], "1 von 1"), "{:?}", alone[0]);
        let last = pages.last().unwrap();
        assert!(last.contains("Notizen 2026"), "{last:?}");
        assert!(has_words(last, "SVS-Nachzahlung 1.234,56"), "{last:?}");
    }

    #[test]
    fn cover_notes_that_overflow_shift_the_first_pages_the_detail_table_lists() {
        let (dir, db) = open_year();
        attach(&db, &dir, "Brief", Some(2026), 1);
        let long = (1..=40)
            .map(|n| format!("Absatz{n}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        write_notes(&db, &long);
        let report = report_of(&db);
        let others = BundleParts {
            receipts: false,
            others: true,
            notes: false,
        };

        let without = pages_of(&pdf(&db, dir.path(), &report, None, others).unwrap());
        let with = pages_of(
            &pdf(
                &db,
                dir.path(),
                &report,
                None,
                BundleParts {
                    notes: true,
                    ..others
                },
            )
            .unwrap(),
        );

        assert_eq!(without.len(), 3);
        assert_eq!(first_page_of(&without[1], "A1"), "3");
        assert_eq!(with.len(), 4);
        assert!(has_words(&with[1], "Absatz40"), "{:?}", with[1]);
        assert!(has_words(&with[2], "Einzelaufstellung"), "{:?}", with[2]);
        assert_eq!(first_page_of(&with[2], "A1"), "4");
        assert!(has_text(&with[3], "Brief 1"), "{:?}", with[3]);
        assert!(!with.join("\n").contains("Notizen 2026"));
    }

    #[test]
    fn notes_stay_out_unless_asked_for_and_asking_without_notes_adds_nothing() {
        let (dir, db) = open_year();
        let report = report_of(&db);
        let alone = pages_of(&pdf(&db, dir.path(), &report, None, BundleParts::default()).unwrap());

        let without_notes = pages_of(&pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap());
        write_notes(&db, SPLIT_NOTES);
        let not_asked = pages_of(&pdf(&db, dir.path(), &report, None, ALL).unwrap());

        assert_eq!(without_notes, alone);
        assert_eq!(not_asked, alone);
        let everything = not_asked.join("\n");
        assert!(!everything.contains("Notizen 2026"), "{everything:?}");
        assert!(!everything.contains("Vermieter"), "{everything:?}");
    }

    #[test]
    fn a_closed_year_exports_its_notes_split_the_same_way_from_their_text() {
        let (dir, db) = open_year();
        write_notes(&db, SPLIT_NOTES);
        close_2026(&db, &dir);
        put(&dir, "snapshots/2026-notes.pdf", &pdf_of("Archiv", 2));
        let report = report_of(&db);

        let alone = pages_of(&pdf(&db, dir.path(), &report, None, BundleParts::default()).unwrap());
        let pages = pages_of(&pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap());

        assert_eq!(pages.len(), alone.len() + 1);
        assert!(has_words(&pages[0], "Vermieter"), "{:?}", pages[0]);
        let last = pages.last().unwrap();
        assert!(last.contains("Notizen 2026"), "{last:?}");
        assert!(has_words(last, "SVS-Nachzahlung 1.234,56"), "{last:?}");
        assert!(!pages.join("\n").contains("Archiv"), "{pages:?}");
    }

    #[test]
    fn a_closed_years_export_does_not_need_its_archived_notes_pdf() {
        let (dir, db) = open_year();
        write_notes(&db, SPLIT_NOTES);
        close_2026(&db, &dir);
        let report = report_of(&db);
        let with_archive = pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap();

        std::fs::remove_file(dir.path().join("snapshots/2026-notes.pdf")).unwrap();
        let without_archive = pdf(&db, dir.path(), &report, None, NOTES_ONLY).unwrap();

        assert_eq!(pages_of(&without_archive), pages_of(&with_archive));
    }

    #[test]
    fn the_page_marks_run_across_the_report_the_documents_and_the_notes_with_one_total() {
        let (dir, db) = year_with_every_kind();
        write_notes(&db, SPLIT_NOTES);
        let parts = BundleParts { notes: true, ..ALL };

        let bytes = pdf(&db, dir.path(), &report_of(&db), Some(&max_muster()), parts).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 8);
        let owner = "Max Muster · SV-Nr 1234 010180";
        for (index, text) in [(0, "1 von 8"), (1, "2 von 8"), (7, "8 von 8")] {
            let mark = format!("{owner} · {text}");
            assert!(
                has_words(&pages[index], &mark),
                "{mark}: {:?}",
                pages[index]
            );
        }
        assert!(has_words(&pages[7], "Notizen 2026"), "{:?}", pages[7]);
        for page in &pages[..2] {
            assert!(has_words(page, "Arbeitnehmerveranlagung 2026"), "{page:?}");
        }
    }

    #[test]
    fn the_report_pages_of_a_bundle_do_not_count_themselves_alone() {
        let (dir, db) = year_with_every_kind();

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert!(has_words(&pages[0], "1 von 7"), "{:?}", pages[0]);
        assert!(has_words(&pages[1], "2 von 7"), "{:?}", pages[1]);
        let first = pages[0].split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(!first.contains("1 von 2"), "{first:?}");
    }

    #[test]
    fn every_bundled_document_page_carries_its_number_in_the_whole_pdf() {
        let (dir, db) = year_with_every_kind();
        write_notes(&db, SPLIT_NOTES);
        let parts = BundleParts { notes: true, ..ALL };

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, parts).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 8);
        for number in 3..=7 {
            let mark = format!("{number} von 8");
            assert!(
                has_text(&pages[number - 1], &mark),
                "{mark}: {:?}",
                pages[number - 1]
            );
        }
    }

    #[test]
    fn a_footed_document_page_keeps_its_stamp_in_the_page_text() {
        let (dir, db) = open_year();
        attach(&db, &dir, "Brief", Some(2026), 1);

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert!(has_text(&pages[2], "A1 · Anlage"), "{:?}", pages[2]);
        assert!(has_text(&pages[2], "Brief 1"), "{:?}", pages[2]);
    }

    #[test]
    fn a_bundle_without_documents_numbers_the_notes_pages_after_the_report() {
        let (dir, db) = open_year();
        write_notes(&db, SPLIT_NOTES);

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, NOTES_ONLY).unwrap());

        assert_eq!(pages.len(), 2);
        assert!(has_words(&pages[0], "1 von 2"), "{:?}", pages[0]);
        assert!(has_words(&pages[1], "Notizen 2026"), "{:?}", pages[1]);
        assert!(has_words(&pages[1], "2 von 2"), "{:?}", pages[1]);
    }

    #[test]
    fn a_draft_bundle_footer_does_not_say_draft_on_any_page() {
        let (dir, db) = year_with_every_kind();

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert!(has_words(&pages[0], "Entwurf"), "{:?}", pages[0]);
        assert_eq!(pages.join("\n").matches("Entwurf").count(), 1);
    }

    #[test]
    fn many_documents_continue_the_table_and_shift_the_page_numbers() {
        let (dir, db) = open_year();
        for n in 1..=60 {
            attach(&db, &dir, &format!("Anlage {n}"), Some(2026), n);
        }

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert_eq!(pages.len(), 63);
        assert!(pages[1].contains("Weitere Dokumente"), "{:?}", pages[1]);
        assert!(!pages[1].contains("Fortsetzung"));
        assert!(
            has_words(&pages[2], "Weitere Dokumente (Fortsetzung)"),
            "{:?}",
            pages[2]
        );
        assert!(has_words(&pages[1], "2 von 63"), "{:?}", pages[1]);
        assert!(has_words(&pages[2], "3 von 63"), "{:?}", pages[2]);
        assert_eq!(first_page_of(&pages[1], "A1"), "4");
        assert_eq!(first_page_of(&pages[2], "A60"), "63");
        assert!(has_text(&pages[3], "Anlage 1 1"), "{:?}", pages[3]);
        assert!(has_text(&pages[62], "Anlage 60 1"), "{:?}", pages[62]);
    }
}

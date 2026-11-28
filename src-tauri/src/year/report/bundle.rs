//! The report with the PDFs behind it, for the tax office (ADR 0086, ADR 0091): the report and its appendix
//! index, then each receipt in its number's order and the year's L16, and the other documents the owner set for
//! the year, by date; the export picks either group or both. Each document's first page is stamped with its
//! number, an other document's also with its note; a PDF that is gone gets a page saying so.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::layout::{self, AppendixEntry, NOTE_LINES};
use super::model::{ReceiptSource, Report};
use crate::db::Db;
use crate::documents::store as documents;
use crate::error::AppResult;
use crate::platform::pdf::write::{self, Font, Run, Sheet};
use crate::platform::pdf::{self, Label, Part, Pdf};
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
}

impl BundleParts {
    pub fn any(self) -> bool {
        self.receipts || self.others
    }
}

/// One document of the appendix.
struct Item {
    /// As the index lists it, `B3 · KZ 720 · Rechnung Buchhandlung`.
    label: String,
    /// As its first page is labelled, `B3 · KZ 720`.
    stamp: String,
    /// Relative to the data folder.
    file: Option<String>,
    note: Option<String>,
}

impl Item {
    fn page_label(&self) -> Label {
        Label {
            stamp: self.stamp.clone(),
            note: self
                .note
                .as_deref()
                .map_or_else(Vec::new, |note| pdf::wrap_note(note, NOTE_LINES)),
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
            stamp,
            file,
            note: None,
        });
    }
    if let Some(l16) = db.read(|c| payslips::annual(c, report.year))?
        && l16.file.is_some()
    {
        items.push(Item {
            label: format!("Lohnzettel (L16) {}", report.year),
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
        let stamp = format!("A{} · Anlage", i + 1);
        items.push(Item {
            label: format!("A{} · {}", i + 1, other.title),
            stamp,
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
    })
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

/// The report followed by the `parts` it asks for.
pub fn pdf(
    db: &Db,
    config_dir: &Path,
    report: &Report,
    identity: Option<&str>,
    parts: BundleParts,
) -> AppResult<Vec<u8>> {
    let items = items(db, report, parts)?;
    let documents: Vec<Vec<u8>> = items
        .iter()
        .map(|item| read(config_dir, item).unwrap_or_else(|| placeholder(item)))
        .collect();
    let mut entries: Vec<AppendixEntry> = items
        .iter()
        .map(|item| AppendixEntry {
            label: item.label.clone(),
            note: item.note.clone(),
            first_page: 0,
        })
        .collect();
    // The page numbers don't change how the index breaks, so a draft gives its length.
    let mut next = layout::pages(report, identity, Some(&entries)).len() + 1;
    for (entry, bytes) in entries.iter_mut().zip(&documents) {
        entry.first_page = next;
        next += Pdf::count_of(bytes).unwrap_or(1);
    }
    let appendix = (!entries.is_empty()).then_some(entries.as_slice());
    let mut parts = vec![Part {
        bytes: write::write_sheets(&layout::pages(report, identity, appendix)),
        label: None,
    }];
    parts.extend(items.iter().zip(documents).map(|(item, bytes)| Part {
        bytes,
        label: Some(item.page_label()),
    }));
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
    use crate::year::report::{Made, build};
    use crate::year::tests::{add_document, insert, open_year};

    const MISSING_NOTE: &str = "Die PDF-Datei fehlt im Datenordner oder ist nicht lesbar.";

    const ALL: BundleParts = BundleParts {
        receipts: true,
        others: true,
    };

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

    fn has_words(page: &str, words: &str) -> bool {
        let found: Vec<&str> = page.split_whitespace().collect();
        words.split_whitespace().all(|w| found.contains(&w))
    }

    /// The page number the index row with `label` ends in.
    fn first_page_of(index: &str, label: &str) -> String {
        index
            .lines()
            .find(|l| l.contains(label))
            .unwrap_or_else(|| panic!("no index row {label}: {index:?}"))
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
    fn the_bundle_holds_the_report_its_index_and_every_document_in_order() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        attach(&db, &dir, "Brief", Some(2026), 1);
        attach(&db, &dir, "Altbrief", Some(2025), 2);
        attach(&db, &dir, "Handbuch", None, 3);

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 8);
        assert!(
            has_words(&pages[0], "Arbeitnehmerveranlagung 2026"),
            "{:?}",
            pages[0]
        );
        assert!(pages[1].contains("Einzelaufstellung"), "{:?}", pages[1]);
        let index = &pages[2];
        assert!(index.contains("Anhang"), "{index:?}");
        assert!(index.contains("ab Seite"), "{index:?}");
        assert!(index.contains("Seite 3 von 3"), "{index:?}");
        for (label, first_page) in [
            ("B1 · KZ 720 · doc-a", "4"),
            ("B2 · KZ 721 · doc-b", "6"),
            ("Lohnzettel (L16) 2026", "7"),
            ("A1 · Brief", "8"),
        ] {
            assert_eq!(first_page_of(index, label), first_page, "{label}");
        }
        for (page, expected) in [
            (3, "Rechnung A 1"),
            (4, "Rechnung A 2"),
            (5, "Rechnung B 1"),
            (6, "Lohnzettel 1"),
            (7, "Brief 1"),
        ] {
            assert!(
                pages[page].contains(expected),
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
        };

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, parts).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 7);
        let index = &pages[2];
        for (label, first_page) in [
            ("B1 · KZ 720 · doc-a", "4"),
            ("B2 · KZ 721 · doc-b", "6"),
            ("Lohnzettel (L16) 2026", "7"),
        ] {
            assert_eq!(first_page_of(index, label), first_page, "{label}");
        }
        assert!(!index.contains("A1"), "{index:?}");
        assert!(pages[3].contains("Rechnung A 1"), "{:?}", pages[3]);
        assert!(pages[6].contains("Lohnzettel 1"), "{:?}", pages[6]);
        assert!(!pages.join("\n").contains("Brief"));
    }

    #[test]
    fn with_only_others_the_other_documents_are_appended_without_receipts_or_payslip() {
        let (dir, db) = year_with_every_kind();
        let parts = BundleParts {
            receipts: false,
            others: true,
        };

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, parts).unwrap();

        let pages = pages_of(&bytes);
        assert_eq!(pages.len(), 4);
        let index = &pages[2];
        assert_eq!(first_page_of(index, "A1 · Brief"), "4");
        assert!(!index.contains("B1"), "{index:?}");
        assert!(!index.contains("B2"), "{index:?}");
        assert!(!index.contains("Lohnzettel"), "{index:?}");
        assert!(pages[3].contains("Brief 1"), "{:?}", pages[3]);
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
        assert!(!everything.contains("ab Seite"), "{everything:?}");
        assert!(!everything.contains("Rechnung"), "{everything:?}");
        assert!(!everything.contains("Brief"), "{everything:?}");
    }

    #[test]
    fn any_is_true_when_receipts_or_others_are_picked() {
        for (receipts, others, expected) in [
            (false, false, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ] {
            let parts = BundleParts { receipts, others };
            assert_eq!(
                parts.any(),
                expected,
                "receipts {receipts}, others {others}"
            );
        }
    }

    #[test]
    fn parts_deserialize_from_camel_case_names() {
        let parts: BundleParts =
            serde_json::from_value(json!({ "receipts": true, "others": false })).unwrap();

        assert_eq!(
            parts,
            BundleParts {
                receipts: true,
                others: false
            }
        );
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
        };

        assert_eq!(
            serde_json::to_value(&contents).unwrap(),
            json!({ "receipts": 3, "missing": 1, "payslip": true, "others": 2 })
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
            }
        );
        assert_eq!(pages.len(), 7);
        for (page, label) in [(3, "B1 · KZ 720 · doc-a"), (4, "B2 · KZ 721 · doc-b")] {
            assert!(has_words(&pages[page], MISSING_NOTE), "{:?}", pages[page]);
            assert!(has_words(&pages[page], label), "{label}: {:?}", pages[page]);
        }
        assert!(pages[5].contains("Lohnzettel 1"), "{:?}", pages[5]);
        for (label, first_page) in [
            ("B1 · KZ 720 · doc-a", "4"),
            ("B2 · KZ 721 · doc-b", "5"),
            ("Lohnzettel (L16) 2026", "6"),
        ] {
            assert_eq!(first_page_of(&pages[2], label), first_page, "{label}");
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
            }
        );
    }

    #[test]
    fn without_anything_to_append_the_report_has_no_index() {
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
            }
        );
        assert_eq!(pages.len(), 1);
        assert!(pages[0].contains("Seite 1 von 1"), "{:?}", pages[0]);
        assert!(!pages.join("\n").contains("Anhang"));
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
        assert!(!pages.join("\n").contains("Anhang"));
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
        for (label, first_page) in [
            ("A1 · Brief", "3"),
            ("A2 · Notiz", "4"),
            ("A3 · Zusatz", "5"),
            ("A4 · Mappe", "6"),
        ] {
            assert_eq!(first_page_of(&pages[1], label), first_page, "{label}");
        }
        for (page, expected) in [
            (2, "Brief 1"),
            (3, "Notiz 1"),
            (4, "Zusatz 1"),
            (5, "Mappe 1"),
        ] {
            assert!(
                pages[page].contains(expected),
                "{expected}: {:?}",
                pages[page]
            );
        }
    }

    #[test]
    fn an_other_documents_note_is_listed_under_it_in_the_index() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        let letter = attach(&db, &dir, "Brief", Some(2026), 1);
        noted(&db, &letter, "Quittung\nStromrechnung");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let pages = pages_of(&bytes);
        let index = &pages[2];
        let at = |text: &str| {
            index
                .find(text)
                .unwrap_or_else(|| panic!("{text}: {index:?}"))
        };
        assert!(at("A1 · Brief") < at("Quittung"), "{index:?}");
        assert!(at("Quittung") < at("Stromrechnung"), "{index:?}");
        assert_eq!(index.matches("Quittung").count(), 1, "{index:?}");
    }

    #[test]
    fn receipts_and_the_payslip_have_no_note_lines_in_the_index_or_on_their_pages() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));
        let letter = attach(&db, &dir, "Brief", Some(2026), 1);
        noted(&db, &letter, "Quittung");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let index = pages_of(&bytes).remove(2);
        let rows: Vec<&str> = index
            .lines()
            .skip_while(|l| !l.contains("B1 · KZ 720"))
            .take(5)
            .collect();
        assert!(rows[0].contains("B1 · KZ 720 · doc-a"), "{rows:?}");
        assert!(rows[1].contains("B2 · KZ 721 · doc-b"), "{rows:?}");
        assert!(rows[2].contains("Lohnzettel (L16) 2026"), "{rows:?}");
        assert!(rows[3].contains("A1 · Brief"), "{rows:?}");
        assert!(rows[4].contains("Quittung"), "{rows:?}");
    }

    fn squares_in(bytes: &[u8]) -> usize {
        bytes.windows(7).filter(|w| *w == b"/Square").count()
    }

    #[test]
    fn an_other_document_with_a_note_gets_the_note_box_on_its_first_page() {
        let (dir, db) = open_year();
        let letter = attach(&db, &dir, "Brief", Some(2026), 1);
        noted(&db, &letter, "Quittung");

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        assert_eq!(squares_in(&bytes), 1);
    }

    #[test]
    fn an_other_document_without_a_note_gets_no_note_box() {
        let (dir, db) = open_year();
        attach(&db, &dir, "Brief", Some(2026), 1);

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        assert_eq!(squares_in(&bytes), 0);
    }

    #[test]
    fn receipts_and_the_payslip_get_no_note_box() {
        let (dir, db) = year_with_two_documents();
        put_documents(&dir);
        annual_payslip(&db, Some("docs/payslips/l16.pdf"));
        put(&dir, "docs/payslips/l16.pdf", &pdf_of("Lohnzettel", 1));

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        assert_eq!(squares_in(&bytes), 0);
    }

    #[test]
    fn a_document_without_a_note_takes_one_index_line() {
        let (dir, db) = open_year();
        attach(&db, &dir, "Brief", Some(2026), 1);

        let bytes = pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap();

        let index = pages_of(&bytes).remove(1);
        assert_eq!(index.lines().filter(|l| l.contains("Brief")).count(), 1);
    }

    #[test]
    fn notes_that_push_the_index_to_a_second_page_shift_every_first_page() {
        let (dir, db) = open_year();
        let note = "Zeile 1\nZeile 2\nZeile 3\nZeile 4\nZeile 5\nZeile 6";
        for n in 1..=6 {
            let id = attach(&db, &dir, &format!("Anlage {n}"), Some(2026), n);
            noted(&db, &id, note);
        }

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert_eq!(pages.len(), 9);
        assert!(!pages[1].contains("Fortsetzung"), "{:?}", pages[1]);
        assert!(
            has_words(&pages[2], "Anhang (Fortsetzung)"),
            "{:?}",
            pages[2]
        );
        assert!(pages[1].contains("A5 · Anlage 5"), "{:?}", pages[1]);
        assert!(!pages[1].contains("A6 · Anlage 6"), "{:?}", pages[1]);
        for (index, label, first_page) in [
            (1, "A1 · Anlage 1", "4"),
            (1, "A5 · Anlage 5", "8"),
            (2, "A6 · Anlage 6", "9"),
        ] {
            assert_eq!(first_page_of(&pages[index], label), first_page, "{label}");
        }
        for (page, expected) in [(3, "Anlage 1 1"), (7, "Anlage 5 1"), (8, "Anlage 6 1")] {
            assert!(
                pages[page].contains(expected),
                "{expected}: {:?}",
                pages[page]
            );
        }
    }

    #[test]
    fn more_than_forty_documents_continue_the_index_and_shift_the_page_numbers() {
        let (dir, db) = open_year();
        for n in 1..=41 {
            attach(&db, &dir, &format!("Anlage {n}"), Some(2026), n);
        }

        let pages = pages_of(&pdf(&db, dir.path(), &report_of(&db), None, ALL).unwrap());

        assert_eq!(pages.len(), 44);
        assert!(pages[1].contains("Anhang"), "{:?}", pages[1]);
        assert!(!pages[1].contains("Fortsetzung"));
        assert!(
            has_words(&pages[2], "Anhang (Fortsetzung)"),
            "{:?}",
            pages[2]
        );
        assert!(has_words(&pages[1], "Seite 2 von 3"), "{:?}", pages[1]);
        assert!(has_words(&pages[2], "Seite 3 von 3"), "{:?}", pages[2]);
        assert_eq!(first_page_of(&pages[1], "A1 · Anlage 1"), "4");
        assert_eq!(first_page_of(&pages[1], "A40 · Anlage 40"), "43");
        assert_eq!(first_page_of(&pages[2], "A41 · Anlage 41"), "44");
        assert!(pages[3].contains("Anlage 1 1"), "{:?}", pages[3]);
        assert!(pages[43].contains("Anlage 41 1"), "{:?}", pages[43]);
    }
}

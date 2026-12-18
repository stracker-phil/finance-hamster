//! The tax year report as a PDF (ADR 0099), for Export Tax Year and for the snapshot taken on closing.

pub mod bundle;
mod details;
mod layout;
pub mod model;
pub mod notes_pdf;
mod paid;

pub use model::{Made, Report, build};

use crate::platform::pdf::write;
use crate::settings::ReportOwner;

/// Where a part's pages sit in the exported PDF: its first page's number and the PDF's page count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbering {
    pub first: usize,
    pub total: usize,
}

/// The report's PDF, naming `owner` on its cover and in every page's footer.
pub fn pdf(report: &Report, owner: &ReportOwner) -> Vec<u8> {
    write::write_sheets(&layout::pages(report, owner, None, None, None))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use chrono::NaiveDate;

    use super::details::{Appendix, AppendixDocument};
    use super::model::{Proof, Receipt, ReceiptSource, ReportKennzahl, ReportPayment, ReportRow};
    use super::*;
    use crate::platform::pdf::Pdf;
    use crate::taxyears::YearState;

    fn owner() -> ReportOwner {
        ReportOwner {
            name: "Mira Beispiel".into(),
            tax_number: "00 000/0000".into(),
            sv_number: String::new(),
        }
    }

    /// The report's PDF; `None` names nobody.
    fn pdf(report: &Report, owner: Option<&ReportOwner>) -> Vec<u8> {
        super::pdf(report, &owner.cloned().unwrap_or_default())
    }

    fn sheets_of(
        report: &Report,
        appendix: Option<&Appendix>,
        notes: Option<&str>,
    ) -> Vec<write::Sheet> {
        layout::pages(report, &ReportOwner::default(), appendix, notes, None)
    }

    fn date(day: u32, month: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn row(n: usize) -> ReportRow {
        ReportRow {
            date: "05.02.2026".into(),
            title: format!("Fachbuch {n}"),
            detail: "Überwiesen".into(),
            amount: "20,00".into(),
            draft: false,
            proof: Proof::Receipt(n as u32),
            payments: Vec::new(),
        }
    }

    fn payments(list: &[(&str, &str)]) -> Vec<ReportPayment> {
        list.iter()
            .map(|(date, amount)| ReportPayment {
                date: (*date).into(),
                label: "Zahlung",
                amount: (*amount).into(),
            })
            .collect()
    }

    fn a_note(number: u32, title: &str, note: &str) -> Receipt {
        Receipt {
            number,
            kz: "720".into(),
            title: title.into(),
            source: ReceiptSource::Document("doc-a".into()),
            note: Some(note.into()),
        }
    }

    fn kennzahl(kz: &str, name: &str, copy: &str, rows: Vec<ReportRow>) -> ReportKennzahl {
        ReportKennzahl {
            tab: TAB_3.into(),
            group: GROUP_WITH_PAUSCHALE.into(),
            kz: kz.into(),
            name: name.into(),
            copy: copy.into(),
            reported: false,
            rows,
        }
    }

    const TAB_3: &str = "3 · Pendlerpauschale/-euro, Werbungskosten";
    const GROUP_WITH_PAUSCHALE: &str =
        "Werbungskosten mit Anrechnung auf das Werbungskostenpauschale";

    /// A Kennzahl the form doesn't know: in the last tab, under no heading.
    fn other_kennzahl(kz: &str, name: &str, copy: &str) -> ReportKennzahl {
        ReportKennzahl {
            tab: "Weitere Kennzahlen".into(),
            group: String::new(),
            ..kennzahl(kz, name, copy, vec![])
        }
    }

    fn report(made: Made, state: YearState, book_rows: usize) -> Report {
        Report {
            year: 2026,
            ruleset: "2026 v1".into(),
            made,
            state,
            total: "118,90".into(),
            kennzahlen: vec![
                kennzahl("720", "Books", "46,90", (1..=book_rows).map(row).collect()),
                kennzahl("721", "Phone", "72,00", vec![]),
                kennzahl("722", "Tips", "0,00", vec![]),
                kennzahl("724", "Parking", "0,00", vec![]),
                other_kennzahl("727", "Fees", "0,00"),
            ],
            answers: vec![],
            open: vec![],
            receipts: vec![],
        }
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

    /// Every word of `words` is among the words of `page`, wherever the extraction put the line breaks.
    fn has_words(page: &str, words: &str) -> bool {
        let found: Vec<&str> = page.split_whitespace().collect();
        words.split_whitespace().all(|w| found.contains(&w))
    }

    fn open_report() -> Report {
        report(Made::Exported(date(20, 11)), YearState::Open, 1)
    }

    #[test]
    fn the_cover_lists_every_kennzahl_with_its_value_and_the_total() {
        let pages = pages_of(&pdf(&open_report(), None));

        for expected in [
            "Arbeitnehmerveranlagung 2026",
            "Kennzahlen für FinanzOnline",
            "720",
            "Books",
            "46,90",
            "721",
            "Phone",
            "72,00",
            "722",
            "724",
            "727",
            "0,00",
            "Summe Werbungskosten",
            "118,90",
            "Regelwerk 2026 v1",
        ] {
            assert!(has_words(&pages[0], expected), "{expected}: {:?}", pages[0]);
        }
    }

    /// The cover's status line, its words joined by single spaces.
    fn status_of(cover: &str) -> String {
        cover
            .lines()
            .find(|l| l.contains("Regelwerk"))
            .unwrap_or_else(|| panic!("no status line: {cover:?}"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The last word of the first line of `page` that contains `text`.
    fn last_word(page: &str, text: &str) -> String {
        page.lines()
            .find(|l| l.contains(text))
            .unwrap_or_else(|| panic!("no line with {text}: {page:?}"))
            .split_whitespace()
            .last()
            .unwrap()
            .to_string()
    }

    #[test]
    fn an_exported_open_year_is_a_draft_in_the_status_line_only() {
        let pages = pages_of(&pdf(&open_report(), None));

        assert_eq!(
            status_of(&pages[0]),
            "Exportiert am 20.11.2026 · Regelwerk 2026 v1 · Entwurf"
        );
        assert_eq!(pages[0].matches("Entwurf").count(), 1, "{:?}", pages[0]);
        assert!(!pages[1].contains("Entwurf"), "{:?}", pages[1]);
    }

    #[test]
    fn every_footer_names_the_year_on_the_left_without_werbungskosten() {
        let sheets = sheets_of(&open_report(), None, None);

        for sheet in &sheets {
            assert_eq!(footer_runs(sheet)[0].text, "Arbeitnehmerveranlagung 2026");
        }
    }

    #[test]
    fn the_footer_of_a_final_report_has_no_draft_mark() {
        let closing = report(Made::Closing(date(13, 11)), YearState::Open, 1);

        let pages = pages_of(&pdf(&closing, None));

        for page in &pages {
            assert!(has_words(page, "Arbeitnehmerveranlagung 2026"), "{page:?}");
            assert!(!page.contains("Entwurf"), "{page:?}");
        }
    }

    #[test]
    fn a_standalone_report_counts_its_own_pages_at_the_right_of_every_footer() {
        let sheets = sheets_of(&open_report(), None, None);

        assert_eq!(footer_right(&sheets[0]), "1 von 2");
        assert_eq!(footer_right(&sheets[1]), "2 von 2");
        let pages = pages_of(&pdf(&open_report(), None));
        assert!(has_words(&pages[0], "1 von 2"), "{:?}", pages[0]);
        assert!(has_words(&pages[1], "2 von 2"), "{:?}", pages[1]);
        assert!(!pages[0].contains("1/2"), "{:?}", pages[0]);
        assert!(!pages[0].contains("Seite"), "{:?}", pages[0]);
    }

    #[test]
    fn the_footer_mark_names_the_owner_before_the_page_number() {
        let owner = ReportOwner {
            sv_number: "1234 010180".into(),
            ..owner()
        };

        let sheets = layout::pages(&open_report(), &owner, None, None, None);

        assert_eq!(
            footer_right(&sheets[0]),
            "Mira Beispiel · Steuernr 00 000/0000 · SV-Nr 1234 010180 · 1 von 2"
        );
        assert_eq!(
            footer_right(&sheets[1]),
            "Mira Beispiel · Steuernr 00 000/0000 · SV-Nr 1234 010180 · 2 von 2"
        );
    }

    #[test]
    fn a_given_total_replaces_the_reports_own_page_count_in_the_footer() {
        let sheets = layout::pages(&open_report(), &owner(), None, None, Some(7));

        assert_eq!(
            footer_right(&sheets[0]),
            "Mira Beispiel · Steuernr 00 000/0000 · 1 von 7"
        );
        assert_eq!(
            footer_right(&sheets[1]),
            "Mira Beispiel · Steuernr 00 000/0000 · 2 von 7"
        );
    }

    #[test]
    fn the_cover_shows_the_numbers_line_for_the_tax_number_the_sv_number_or_both() {
        for (tax, sv, expected) in [
            ("00 000/0000", "", Some("Steuernummer 00 000/0000")),
            ("", "1234 010180", Some("SV-Nummer 1234 010180")),
            (
                "00 000/0000",
                "1234 010180",
                Some("Steuernummer 00 000/0000 · SV-Nummer 1234 010180"),
            ),
            ("", "", None),
        ] {
            let owner = ReportOwner {
                tax_number: tax.into(),
                sv_number: sv.into(),
                ..owner()
            };

            let cover = pages_of(&pdf(&open_report(), Some(&owner))).remove(0);

            let line = cover
                .lines()
                .find(|l| l.contains("Steuernummer") || l.contains("SV-Nummer"))
                .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "));
            assert_eq!(line.as_deref(), expected, "{tax:?} {sv:?}: {cover:?}");
            assert!(has_words(&cover, "Mira Beispiel"), "{cover:?}");
        }
    }

    #[test]
    fn the_cover_names_the_numbers_even_without_a_name() {
        let owner = ReportOwner {
            name: String::new(),
            sv_number: "1234 010180".into(),
            ..owner()
        };

        let cover = pages_of(&pdf(&open_report(), Some(&owner))).remove(0);

        assert!(has_words(&cover, "SV-Nummer 1234 010180"), "{cover:?}");
        assert!(!cover.contains("Mira"), "{cover:?}");
    }

    /// The black and the muted runs on the lowest line of the sheet, left to right.
    fn footer_runs(sheet: &write::Sheet) -> Vec<&write::Run> {
        let all = || sheet.runs.iter().chain(&sheet.muted);
        let lowest = all().map(|r| r.y).fold(f32::MAX, f32::min);
        let mut runs: Vec<_> = all().filter(|r| r.y == lowest).collect();
        runs.sort_by(|a, b| a.x.total_cmp(&b.x));
        runs
    }

    /// The footer's mark at the right, its pieces joined.
    fn footer_right(sheet: &write::Sheet) -> String {
        footer_runs(sheet)[1..]
            .iter()
            .map(|r| r.text.as_str())
            .collect()
    }

    fn footer_texts(runs: &[write::Run], y: f32) -> Vec<&str> {
        let mut at: Vec<_> = runs.iter().filter(|r| r.y == y).collect();
        at.sort_by(|a, b| a.x.total_cmp(&b.x));
        at.into_iter().map(|r| r.text.as_str()).collect()
    }

    fn full_owner() -> ReportOwner {
        ReportOwner {
            sv_number: "1234 010180".into(),
            ..owner()
        }
    }

    #[test]
    fn the_footer_values_are_black_and_the_labels_and_the_total_are_muted() {
        let sheets = layout::pages(&open_report(), &full_owner(), None, None, None);
        let y = footer_runs(&sheets[0])[0].y;

        assert_eq!(
            footer_texts(&sheets[0].runs, y),
            ["Mira Beispiel", "00 000/0000", "1234 010180", "1"]
        );
        assert_eq!(
            footer_texts(&sheets[0].muted, y),
            [
                "Arbeitnehmerveranlagung 2026",
                " · ",
                "Steuernr ",
                " · ",
                "SV-Nr ",
                " · ",
                " von 2"
            ]
        );
    }

    #[test]
    fn the_footer_of_an_unnamed_owner_is_the_black_page_number_over_a_muted_total() {
        let sheets = sheets_of(&open_report(), None, None);
        let y = footer_runs(&sheets[1])[0].y;

        assert_eq!(footer_texts(&sheets[1].runs, y), ["2"]);
        assert_eq!(
            footer_texts(&sheets[1].muted, y),
            ["Arbeitnehmerveranlagung 2026", " von 2"]
        );
    }

    #[test]
    fn the_footer_pieces_abut_and_the_mark_ends_at_the_page_mark_margin() {
        use crate::platform::pdf::MARK_MARGIN;
        use crate::platform::pdf::metrics::width;

        for owner in [ReportOwner::default(), owner(), full_owner()] {
            let sheets = layout::pages(&open_report(), &owner, None, None, None);
            for sheet in &sheets {
                let runs = footer_runs(sheet);
                let mark = &runs[1..];
                for pair in mark.windows(2) {
                    let end = pair[0].x + width(pair[0].font, pair[0].size, &pair[0].text);
                    assert!((end - pair[1].x).abs() < 0.01, "{owner:?}: {pair:?}");
                }
                let last = mark.last().unwrap();
                let end = last.x + width(last.font, last.size, &last.text);
                let margin = write::A4_WIDTH - MARK_MARGIN as f32;
                assert!((end - margin).abs() < 0.01, "{owner:?}: {end}");
            }
        }
    }

    #[test]
    fn the_footer_headline_at_the_left_is_muted_and_starts_at_the_page_mark_margin() {
        use crate::platform::pdf::MARK_MARGIN;

        let sheets = sheets_of(&open_report(), None, None);

        for sheet in &sheets {
            let left = footer_runs(sheet)[0];
            assert_eq!(left.text, "Arbeitnehmerveranlagung 2026");
            assert_eq!(left.x, MARK_MARGIN as f32);
            assert_eq!(left.y, MARK_MARGIN as f32 + 2.0);
            assert!(sheet.muted.contains(left), "{left:?}");
            assert!(!sheet.runs.contains(left), "{left:?}");
        }
    }

    #[test]
    fn the_cover_status_line_ends_at_the_right_margin() {
        use crate::platform::pdf::metrics::width;

        let sheets = sheets_of(&open_report(), None, None);

        let status = sheets[0]
            .runs
            .iter()
            .find(|r| r.text.starts_with("Exportiert am"))
            .unwrap();
        let end = status.x + width(status.font, status.size, &status.text);
        assert!((end - layout::RIGHT).abs() < 0.01, "{end}");
    }

    #[test]
    fn the_cover_runs_from_the_headline_and_the_form_down_to_the_status_line_above_the_footer() {
        let pages = pages_of(&pdf(&open_report(), Some(&owner())));
        let lines: Vec<&str> = pages[0].lines().collect();
        let at = |text: &str| {
            lines
                .iter()
                .position(|l| has_words(l, text))
                .unwrap_or_else(|| panic!("{text}: {:?}", pages[0]))
        };

        let order = [
            at("Arbeitnehmerveranlagung 2026"),
            at("Werbungskosten · Formular L1"),
            at("Mira Beispiel"),
            at("Steuernummer 00 000/0000"),
            at("Kennzahlen für FinanzOnline"),
            at("Exportiert am 20.11.2026 · Regelwerk 2026 v1 · Entwurf"),
            at("1 von 2"),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    }

    #[test]
    fn the_name_and_the_tax_number_are_on_separate_lines() {
        let pages = pages_of(&pdf(&open_report(), Some(&owner())));

        let name = pages[0].lines().find(|l| has_words(l, "Mira Beispiel"));
        let number = pages[0]
            .lines()
            .find(|l| has_words(l, "Steuernummer 00 000/0000"));

        assert!(name.is_some() && number.is_some(), "{:?}", pages[0]);
        assert!(!has_words(name.unwrap(), "Steuernummer"), "{name:?}");
        assert!(!has_words(number.unwrap(), "Mira"), "{number:?}");
    }

    #[test]
    fn amounts_over_a_thousand_keep_their_grouping_on_the_cover_and_in_the_details() {
        let mut big = open_report();
        big.total = "1.480,00".into();
        big.kennzahlen[0].copy = "1.480,00".into();
        big.kennzahlen[0].rows[0].amount = "1.480,00".into();

        let pages = pages_of(&pdf(&big, None));

        assert!(has_words(&pages[0], "1.480,00"), "{:?}", pages[0]);
        assert!(has_words(&pages[1], "1.480,00"), "{:?}", pages[1]);
        let on_cover = pages[0].matches("1.480,00").count();
        assert_eq!(on_cover, 2, "{:?}", pages[0]);
    }

    #[test]
    fn a_closing_snapshot_names_the_closing_date_and_the_ruleset_only() {
        let closing = report(Made::Closing(date(13, 11)), YearState::Open, 1);

        let pages = pages_of(&pdf(&closing, None));

        assert_eq!(
            status_of(&pages[0]),
            "Abgeschlossen am 13.11.2026 · Regelwerk 2026 v1"
        );
    }

    #[test]
    fn an_export_of_a_closed_year_says_so_once_in_the_status_line_and_is_no_draft() {
        let closed = report(Made::Exported(date(20, 11)), YearState::Closed, 1);

        let pages = pages_of(&pdf(&closed, None));

        assert_eq!(
            status_of(&pages[0]),
            "Exportiert am 20.11.2026 · Regelwerk 2026 v1 · Steuerjahr abgeschlossen"
        );
        assert_eq!(pages[0].matches("Steuerjahr abgeschlossen").count(), 1);
        assert!(pages.iter().all(|p| !p.contains("Entwurf")), "{pages:?}");
    }

    #[test]
    fn the_cover_has_no_hints_section() {
        let pages = pages_of(&pdf(&open_report(), None));

        assert!(!pages[0].contains("Hinweise"), "{:?}", pages[0]);
    }

    #[test]
    fn the_cover_does_not_state_that_only_werbungskosten_are_included() {
        let pages = pages_of(&pdf(&open_report(), None));

        assert!(
            !has_words(&pages[0], "Enthält nur Werbungskosten"),
            "{:?}",
            pages[0]
        );
    }

    #[test]
    fn a_year_without_rows_is_one_page_without_the_detail_list() {
        let empty = report(Made::Exported(date(20, 11)), YearState::Open, 0);

        let pages = pages_of(&pdf(&empty, None));

        assert_eq!(pages.len(), 1);
        assert!(has_words(&pages[0], "1 von 1"), "{:?}", pages[0]);
        assert!(!pages[0].contains("Einzelaufstellung"));
    }

    #[test]
    fn the_rows_follow_the_cover_on_a_detail_page_with_their_columns() {
        let pages = pages_of(&pdf(&open_report(), None));

        assert_eq!(pages.len(), 2);
        for expected in [
            "Einzelaufstellung",
            "Datum",
            "Beschreibung",
            "Details",
            "Betrag",
            "Beleg",
            "KZ 720 · Books",
            "05.02.2026",
            "Fachbuch 1",
            "Überwiesen",
            "20,00",
            "B1",
        ] {
            assert!(has_words(&pages[1], expected), "{expected}: {:?}", pages[1]);
        }
        assert!(!pages[1].contains("(Fortsetzung)"));
    }

    #[test]
    fn a_row_shows_its_proof_as_a_number_a_dash_or_a_missing_note() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![
            ReportRow {
                proof: Proof::Receipt(7),
                ..row(1)
            },
            ReportRow {
                proof: Proof::NotNeeded,
                title: "Fahrt".into(),
                ..row(2)
            },
            ReportRow {
                proof: Proof::Missing,
                draft: true,
                title: "Prüfungsgebühr".into(),
                ..row(3)
            },
        ];

        let pages = pages_of(&pdf(&report, None));

        for expected in ["B7", "Fahrt", "fehlt", "Prüfungsgebühr (Entwurf)"] {
            assert!(pages[1].contains(expected), "{expected}: {:?}", pages[1]);
        }
    }

    #[test]
    fn a_receipts_note_is_printed_under_every_row_it_proves_in_the_summary() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![
            ReportRow {
                proof: Proof::Receipt(1),
                ..row(1)
            },
            ReportRow {
                proof: Proof::Receipt(1),
                ..row(2)
            },
            ReportRow {
                proof: Proof::NotNeeded,
                ..row(3)
            },
        ];
        report.receipts = vec![Receipt {
            number: 1,
            kz: "720".into(),
            title: "Fachbuch 1".into(),
            source: ReceiptSource::Document("doc-a".into()),
            note: Some("Seminar\nTeilnahme".into()),
        }];

        let details = pages_of(&pdf(&report, None)).remove(1);

        let lines: Vec<&str> = details.lines().collect();
        for (title, next) in [("Fachbuch 1", "Seminar"), ("Fachbuch 2", "Seminar")] {
            let at = lines
                .iter()
                .position(|l| l.contains(title))
                .unwrap_or_else(|| panic!("{title}: {details:?}"));
            assert!(lines[at + 1].contains(next), "{title}: {details:?}");
            assert!(lines[at + 2].contains("Teilnahme"), "{title}: {details:?}");
        }
        assert_eq!(details.matches("Seminar").count(), 2, "{details:?}");
    }

    #[test]
    fn a_receipts_note_in_the_summary_is_capped_at_six_lines_per_row() {
        let mut report = open_report();
        report.receipts = vec![Receipt {
            number: 1,
            kz: "720".into(),
            title: "Fachbuch 1".into(),
            source: ReceiptSource::Document("doc-a".into()),
            note: Some(
                (1..=10)
                    .map(|n| format!("Zeile {n}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        }];

        let details = pages_of(&pdf(&report, None)).remove(1);

        assert_eq!(details.matches("Zeile").count(), 6, "{details:?}");
        assert!(!details.contains("Zeile 7"), "{details:?}");
    }

    #[test]
    fn each_payment_is_its_own_line_right_under_the_row_in_order() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![
            ReportRow {
                payments: payments(&[("05.03.", "50,00"), ("05.04.", "61,42"), ("05.05.", "7,00")]),
                ..row(1)
            },
            row(2),
        ];

        let details = pages_of(&pdf(&report, None)).remove(1);

        let lines: Vec<&str> = details.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.contains("Fachbuch 1"))
            .unwrap_or_else(|| panic!("{details:?}"));
        for (offset, (day, amount)) in
            [("05.03.", "50,00"), ("05.04.", "61,42"), ("05.05.", "7,00")]
                .into_iter()
                .enumerate()
        {
            let line = lines[at + 1 + offset];
            assert!(
                line.split_whitespace().eq(["Zahlung", "am", day, amount]),
                "{line:?}: {details:?}"
            );
        }
        assert!(lines[at + 4].contains("Fachbuch 2"), "{details:?}");
    }

    #[test]
    fn a_rows_payments_follow_the_receipts_note_under_it() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![ReportRow {
            payments: payments(&[("05.03.", "50,00"), ("05.04.", "61,42")]),
            ..row(1)
        }];
        report.receipts = vec![a_note(1, "Fachbuch 1", "Seminar")];

        let details = pages_of(&pdf(&report, None)).remove(1);

        let lines: Vec<&str> = details.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.contains("Fachbuch 1"))
            .unwrap_or_else(|| panic!("{details:?}"));
        assert!(lines[at + 1].contains("Seminar"), "{details:?}");
        assert!(
            lines[at + 2].contains("Zahlung") && lines[at + 2].contains("50,00"),
            "{details:?}"
        );
        assert!(
            lines[at + 3].contains("Zahlung") && lines[at + 3].contains("61,42"),
            "{details:?}"
        );
    }

    fn runs_with<'a>(sheets: &'a [write::Sheet], text: &str) -> Vec<&'a write::Run> {
        sheets
            .iter()
            .flat_map(|s| s.runs.iter().chain(&s.muted))
            .filter(|r| r.text == text)
            .collect()
    }

    fn run_with<'a>(sheets: &'a [write::Sheet], text: &str) -> &'a write::Run {
        let runs = runs_with(sheets, text);
        assert_eq!(runs.len(), 1, "{text}: {runs:?}");
        runs[0]
    }

    #[test]
    fn notes_and_payments_sit_on_the_tables_columns_in_the_body_size_in_gray() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![ReportRow {
            payments: payments(&[("30.03.", "1,99"), ("30.04.", "1.234,56")]),
            ..row(1)
        }];
        report.receipts = vec![a_note(1, "Fachbuch 1", "Seminar")];

        let sheets = sheets_of(&report, None, None);

        let title = run_with(&sheets, "Fachbuch 1");
        let detail = run_with(&sheets, "Überwiesen");
        let date = run_with(&sheets, "05.02.2026");
        let note = run_with(&sheets, "Seminar");
        let label = run_with(&sheets, "Zahlung am 30.03.");
        let second = run_with(&sheets, "Zahlung am 30.04.");
        let small = run_with(&sheets, "1,99");
        let large = run_with(&sheets, "1.234,56");
        assert_eq!(note.x, title.x);
        assert_eq!(label.x, title.x);
        assert_eq!(second.x, title.x);
        let edge =
            |r: &write::Run| r.x + crate::platform::pdf::metrics::width(r.font, r.size, &r.text);
        assert!(
            (edge(small) - edge(large)).abs() < 0.01,
            "{small:?} {large:?}"
        );
        assert!(edge(small) > detail.x, "{small:?} {detail:?}");
        for sub in [note, label, second, small, large] {
            assert_eq!(sub.size, title.size, "{sub:?}");
        }
        let muted: Vec<&write::Run> = sheets.iter().flat_map(|s| &s.muted).collect();
        for sub in [note, label, second, small, large] {
            assert!(muted.contains(&sub), "{sub:?}");
        }
        for plain in [title, detail, date] {
            assert!(!muted.contains(&plain), "{plain:?}");
        }
        assert!(note.y > label.y, "{note:?} {label:?}");
    }

    #[test]
    fn only_row_dates_and_the_header_sit_in_the_date_column() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![
            ReportRow {
                payments: payments(&[("30.03.", "1,99"), ("30.04.", "1.234,56")]),
                ..row(1)
            },
            row(2),
        ];
        let sheets = sheets_of(&report, None, None);
        let date_x = run_with(&sheets, "Datum").x;
        let body_size = run_with(&sheets, "Fachbuch 1").size;

        let in_column: Vec<&str> = sheets[1]
            .runs
            .iter()
            .chain(&sheets[1].muted)
            .filter(|r| r.x == date_x && r.size == body_size)
            .map(|r| r.text.as_str())
            .collect();

        assert!(!in_column.is_empty());
        for text in in_column {
            let parts: Vec<&str> = text.split('.').collect();
            let is_full_date = parts.len() == 3
                && [2, 2, 4]
                    .iter()
                    .zip(&parts)
                    .all(|(n, p)| p.len() == *n && p.chars().all(|c| c.is_ascii_digit()));
            assert!(is_full_date || text == "Datum", "{text}");
        }
    }

    #[test]
    fn a_note_under_a_further_document_starts_at_the_title_column() {
        let appendix = appendix_of(noted_documents(1, 1));

        let sheets = sheets_of(&open_report(), Some(&appendix), None);

        assert_eq!(
            run_with(&sheets, "Zeile 1").x,
            run_with(&sheets, "Anlage 1").x
        );
    }

    #[test]
    fn a_payment_that_gave_money_back_is_labelled_rueckzahlung() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![ReportRow {
            payments: vec![ReportPayment {
                date: "02.04.".into(),
                label: "Rückzahlung",
                amount: "20,00".into(),
            }],
            ..row(1)
        }];

        let details = pages_of(&pdf(&report, None)).remove(1);

        assert!(
            details.lines().any(|l| l.split_whitespace().eq([
                "Rückzahlung",
                "am",
                "02.04.",
                "20,00"
            ])),
            "{details:?}"
        );
    }

    #[test]
    fn a_row_without_payments_prints_no_payment_lines() {
        let details = pages_of(&pdf(&open_report(), None)).remove(1);

        assert!(!details.contains("Zahlung"), "{details:?}");
    }

    #[test]
    fn a_row_with_many_payments_moves_whole_to_the_next_page() {
        let list: Vec<(String, String)> = (1..=8)
            .map(|n| (format!("{n:02}.03."), format!("{n}7,00")))
            .collect();
        let list: Vec<(&str, &str)> = list.iter().map(|(d, a)| (d.as_str(), a.as_str())).collect();
        let moved = (2..=120).find_map(|count| {
            let mut long = report(Made::Exported(date(20, 11)), YearState::Open, count);
            long.kennzahlen[0].rows[count - 1].payments = payments(&list);
            let pages = pages_of(&pdf(&long, None));
            let last = format!("Fachbuch {count}");
            let before = format!("Fachbuch {}", count - 1);
            (pages.len() > 2 && pages[1].contains(&before) && pages[2].contains(&last))
                .then_some(pages)
        });

        let pages = moved.expect("a row that moves to the third page");
        assert!(!pages[1].contains("Zahlung"), "{:?}", pages[1]);
        assert_eq!(pages[2].matches("Zahlung").count(), 8, "{:?}", pages[2]);
    }

    #[test]
    fn many_rows_continue_on_further_pages_with_the_heads_repeated() {
        let long = report(Made::Exported(date(20, 11)), YearState::Open, 120);

        let pages = pages_of(&pdf(&long, None));

        let count = pages.len();
        assert!(count >= 4, "{count}");
        assert!(pages[1].contains("Einzelaufstellung"));
        assert!(!pages[1].contains("(Fortsetzung)"));
        for page in &pages[2..] {
            for expected in [
                "KZ 720 · Books (Fortsetzung)",
                "Datum",
                "Beschreibung",
                "Beleg",
            ] {
                assert!(page.contains(expected), "{expected}: {page:?}");
            }
        }
        for (i, page) in pages.iter().enumerate() {
            let mark = format!("{} von {count}", i + 1);
            assert!(has_words(page, &mark), "{mark}: {page:?}");
        }
        assert!(pages[count - 1].contains("Fachbuch 120"));
    }

    #[test]
    fn the_identity_line_is_printed_only_when_given() {
        let with = pages_of(&pdf(&open_report(), Some(&owner())));
        let without = pages_of(&pdf(&open_report(), None));

        assert!(has_words(&with[0], "Mira Beispiel"), "{:?}", with[0]);
        assert!(
            has_words(&with[0], "Steuernummer 00 000/0000"),
            "{:?}",
            with[0]
        );
        assert!(!without[0].contains("Mira Beispiel"));
        assert!(!without[0].contains("Steuernummer"));
        assert!(!without[0].contains("Steuernr"));
    }

    #[test]
    fn open_points_appear_on_the_cover_and_a_long_list_is_counted_off() {
        let mut report = open_report();
        report.open = (1..=10).map(|n| format!("Punkt {n}: offen")).collect();

        let cover = pages_of(&pdf(&report, None)).remove(0);

        assert!(has_words(&cover, "Noch offen"), "{cover:?}");
        assert!(has_words(&cover, "Punkt 8: offen"), "{cover:?}");
        assert!(!has_words(&cover, "Punkt 9: offen"), "{cover:?}");
        assert!(has_words(&cover, "und 2 weitere"), "{cover:?}");
    }

    #[test]
    fn answers_are_listed_on_the_cover() {
        let mut report = open_report();
        report.answers = vec![("Telearbeitstage".into(), "30 days".into())];

        let cover = pages_of(&pdf(&report, None)).remove(0);

        assert!(cover.contains("Angaben"), "{cover:?}");
        assert!(cover.contains("Telearbeitstage"));
        assert!(cover.contains("30 days"));
    }

    fn document(n: usize) -> AppendixDocument {
        AppendixDocument {
            code: format!("A{n}"),
            date: "03.04.2026".into(),
            title: format!("Anlage {n}"),
            note: None,
            first_page: 100 + n,
        }
    }

    /// `count` documents that each carry a note of `lines` short lines, `Zeile 1`, `Zeile 2`, ….
    fn noted_documents(count: usize, lines: usize) -> Vec<AppendixDocument> {
        let note = (1..=lines)
            .map(|n| format!("Zeile {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        (1..=count)
            .map(|n| AppendixDocument {
                note: Some(note.clone()),
                ..document(n)
            })
            .collect()
    }

    fn appendix_of(documents: Vec<AppendixDocument>) -> Appendix {
        Appendix {
            receipts: BTreeMap::from([(1, 3)]),
            documents,
        }
    }

    fn pages_with_appendix(report: &Report, appendix: &Appendix) -> Vec<String> {
        pages_of(&write::write_sheets(&sheets_of(
            report,
            Some(appendix),
            None,
        )))
    }

    fn pages_with_notes(report: &Report, appendix: Option<&Appendix>, notes: &str) -> Vec<String> {
        pages_of(&write::write_sheets(&sheets_of(
            report,
            appendix,
            Some(notes),
        )))
    }

    /// `count` one-word paragraphs, `Absatz1`, `Absatz2`, ….
    fn paragraphs(count: usize) -> String {
        (1..=count)
            .map(|n| format!("Absatz{n}"))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    #[test]
    fn cover_notes_come_below_the_answers_and_above_the_status_line() {
        let mut report = open_report();
        report.answers = vec![("Telearbeitstage".into(), "30 days".into())];
        report.open = vec!["Beleg fehlt".into()];

        let pages = pages_with_notes(&report, None, "SVS-Nachzahlung 1.234,56");

        assert_eq!(pages.len(), 2);
        let cover = &pages[0];
        let at = |text: &str| {
            cover
                .lines()
                .position(|line| has_words(line, text))
                .unwrap_or_else(|| panic!("{text}: {cover:?}"))
        };
        let notes = at("SVS-Nachzahlung 1.234,56");
        assert!(at("Summe Werbungskosten") < notes, "{cover:?}");
        assert!(at("Angaben") < notes, "{cover:?}");
        assert!(at("Noch offen") < notes, "{cover:?}");
        assert!(notes < at("Exportiert am"), "{cover:?}");
    }

    fn black_strokes(sheet: &write::Sheet) -> Vec<&write::Stroke> {
        sheet.strokes.iter().filter(|s| s.gray == 0.0).collect()
    }

    fn run_y(sheet: &write::Sheet, text: &str) -> f32 {
        let runs: Vec<_> = sheet.runs.iter().filter(|r| r.text == text).collect();
        assert_eq!(runs.len(), 1, "{text}: {runs:?}");
        runs[0].y
    }

    #[test]
    fn the_cover_names_each_tab_and_group_once_above_its_kennzahlen() {
        let sheets = sheets_of(&open_report(), None, None);

        let tab = format!("Reiter {TAB_3}");
        let y = |text: &str| run_y(&sheets[0], text);
        assert!(y(&tab) > y(GROUP_WITH_PAUSCHALE));
        assert!(y(GROUP_WITH_PAUSCHALE) > y("720"));
        assert!(y("724") > y("Reiter Weitere Kennzahlen"));
        assert!(y("Reiter Weitere Kennzahlen") > y("727"));
    }

    #[test]
    fn the_sum_row_has_no_black_rule_and_the_kennzahl_rows_keep_their_light_rules() {
        let sheets = sheets_of(&open_report(), None, None);

        assert!(black_strokes(&sheets[0]).is_empty());
        let light = sheets[0]
            .strokes
            .iter()
            .filter(|s| s.gray == layout::LIGHT && s.width == 0.5)
            .count();
        assert_eq!(light, 5);
    }

    #[test]
    fn the_sum_row_is_bold_and_sits_twenty_points_below_the_last_kennzahl() {
        let sheets = sheets_of(&open_report(), None, None);

        let sum = sheets[0]
            .runs
            .iter()
            .find(|r| r.text == "Summe Werbungskosten")
            .unwrap();
        assert_eq!(sum.font, write::Font::HelveticaBold);
        assert_eq!(run_y(&sheets[0], "727") - sum.y, 20.0);
    }

    #[test]
    fn consecutive_kennzahl_rows_are_seventeen_points_apart() {
        let sheets = sheets_of(&open_report(), None, None);

        assert_eq!(run_y(&sheets[0], "720") - run_y(&sheets[0], "721"), 17.0);
    }

    #[test]
    fn cover_notes_get_one_black_rule_above_their_title_which_is_above_the_text() {
        let mut report = open_report();
        report.answers = vec![("Telearbeitstage".into(), "30 days".into())];

        let sheets = sheets_of(&report, None, Some("Kurz"));

        let black = black_strokes(&sheets[0]);
        assert_eq!(black.len(), 1);
        let rule = black[0];
        assert_eq!(rule.from.0, layout::LEFT);
        assert_eq!(rule.to.0, layout::RIGHT);
        assert_eq!(rule.from.1, rule.to.1);
        assert_eq!(rule.width, 0.75);
        let title = sheets[0]
            .runs
            .iter()
            .find(|r| r.text == "Sonstige Notizen")
            .unwrap();
        assert_eq!(title.font, write::Font::HelveticaBold);
        assert_eq!(title.size, 11.0);
        assert_eq!(title.x, layout::LEFT);
        assert!(run_y(&sheets[0], "Telearbeitstage") > rule.from.1);
        assert!(rule.from.1 > title.y);
        assert!(title.y > run_y(&sheets[0], "Kurz"));
    }

    #[test]
    fn without_cover_notes_there_is_no_notes_title() {
        let sheets = sheets_of(&open_report(), None, None);

        let titled = sheets
            .iter()
            .flat_map(|s| &s.runs)
            .any(|r| r.text == "Sonstige Notizen");
        assert!(!titled);
        assert!(black_strokes(&sheets[0]).is_empty());
    }

    #[test]
    fn a_title_that_does_not_fit_under_the_cover_opens_a_new_page_without_the_rule() {
        let mut report = open_report();
        report.answers = (1..=30)
            .map(|n| (format!("Angabe {n}"), format!("{n} days")))
            .collect();

        let sheets = sheets_of(&report, None, Some("Kurz"));

        assert!(black_strokes(&sheets[0]).is_empty());
        assert!(black_strokes(&sheets[1]).is_empty());
        assert!(sheets[0].runs.iter().all(|r| r.text != "Sonstige Notizen"));
        assert_eq!(run_y(&sheets[1], "Sonstige Notizen"), layout::TOP);
        assert!(run_y(&sheets[1], "Kurz") < layout::TOP);
    }

    #[test]
    fn long_cover_notes_continue_on_the_next_page_before_the_detail_table() {
        let pages = pages_with_notes(&open_report(), None, &paragraphs(40));

        assert_eq!(pages.len(), 3);
        assert!(has_words(&pages[0], "Absatz1"), "{:?}", pages[0]);
        assert!(!has_words(&pages[0], "Absatz40"), "{:?}", pages[0]);
        assert!(has_words(&pages[1], "Absatz40"), "{:?}", pages[1]);
        assert!(!pages[1].contains("Einzelaufstellung"), "{:?}", pages[1]);
        assert!(has_words(&pages[2], "Einzelaufstellung"), "{:?}", pages[2]);
        assert!(!pages[2].contains("Absatz"), "{:?}", pages[2]);
        for (i, page) in pages.iter().enumerate() {
            assert!(has_words(page, &format!("{} von 3", i + 1)), "{page:?}");
            assert!(has_words(page, "Arbeitnehmerveranlagung 2026"), "{page:?}");
        }
    }

    #[test]
    fn the_status_line_stays_on_the_first_page_however_far_the_notes_run() {
        let pages = pages_with_notes(&open_report(), None, &paragraphs(40));

        assert!(
            has_words(&pages[0], "Exportiert am 20.11.2026"),
            "{:?}",
            pages[0]
        );
        for page in &pages[1..] {
            assert!(!page.contains("Exportiert am"), "{page:?}");
            assert!(!page.contains("Regelwerk"), "{page:?}");
        }
    }

    #[test]
    fn cover_notes_that_fit_leave_the_page_count_alone() {
        let report = open_report();

        let alone = pages_of(&pdf(&report, None));
        let pages = pages_with_notes(&report, None, "Kurz");

        assert_eq!(pages.len(), alone.len());
        assert!(has_words(&pages[0], "Kurz"), "{:?}", pages[0]);
    }

    #[test]
    fn with_an_appendix_each_row_shows_its_receipts_first_page_or_a_dash() {
        let mut report = open_report();
        report.kennzahlen[0].rows = vec![
            row(1),
            row(2),
            ReportRow {
                proof: Proof::NotNeeded,
                title: "Fahrt".into(),
                ..row(3)
            },
        ];

        let pages = pages_with_appendix(&report, &appendix_of(vec![]));

        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1].matches("Seite").count(), 1, "{:?}", pages[1]);
        assert_eq!(last_word(&pages[1], "Fachbuch 1"), "3");
        assert_eq!(last_word(&pages[1], "Fachbuch 2"), "–");
        assert_eq!(last_word(&pages[1], "Fahrt"), "–");
    }

    #[test]
    fn without_an_appendix_there_is_no_page_column_and_no_further_documents() {
        let pages = pages_of(&pdf(&open_report(), None));

        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1].matches("Seite").count(), 0, "{:?}", pages[1]);
        assert_eq!(last_word(&pages[1], "Fachbuch 1"), "B1");
        assert!(!pages[1].contains("Weitere Dokumente"), "{:?}", pages[1]);
    }

    #[test]
    fn further_documents_follow_the_kennzahl_groups_with_code_date_title_and_page() {
        let l16 = AppendixDocument {
            code: "L16".into(),
            date: String::new(),
            title: "Lohnzettel (L16) 2026".into(),
            first_page: 7,
            ..document(0)
        };
        let letter = AppendixDocument {
            title: "Brief".into(),
            first_page: 8,
            ..document(1)
        };

        let pages = pages_with_appendix(&open_report(), &appendix_of(vec![l16, letter]));

        assert_eq!(pages.len(), 2);
        let page = &pages[1];
        let at = |text: &str| {
            page.find(text)
                .unwrap_or_else(|| panic!("{text}: {page:?}"))
        };
        assert!(at("KZ 720 · Books") < at("Weitere Dokumente"), "{page:?}");
        assert!(at("Weitere Dokumente") < at("Lohnzettel"), "{page:?}");
        assert!(at("Lohnzettel") < at("Brief"), "{page:?}");
        assert_eq!(last_word(page, "Lohnzettel"), "7");
        assert_eq!(last_word(page, "Brief"), "8");
        let letter_line = page.lines().find(|l| l.contains("Brief")).unwrap();
        assert!(has_words(letter_line, "03.04.2026 A1"), "{letter_line:?}");
    }

    #[test]
    fn a_year_without_rows_still_gets_a_detail_page_when_there_are_further_documents() {
        let empty = report(Made::Exported(date(20, 11)), YearState::Open, 0);

        let with_documents = pages_with_appendix(&empty, &appendix_of(vec![document(1)]));
        let without_documents = pages_with_appendix(&empty, &appendix_of(vec![]));

        assert_eq!(with_documents.len(), 2);
        assert!(has_words(&with_documents[1], "Einzelaufstellung"));
        assert!(has_words(&with_documents[1], "Weitere Dokumente"));
        assert!(!with_documents[1].contains("KZ 720"));
        assert_eq!(without_documents.len(), 1);
    }

    #[test]
    fn a_documents_note_is_wrapped_under_its_title_and_capped_at_six_lines() {
        let appendix = appendix_of(noted_documents(1, 10));

        let page = pages_with_appendix(&open_report(), &appendix).remove(1);

        let at = |text: &str| {
            page.find(text)
                .unwrap_or_else(|| panic!("{text}: {page:?}"))
        };
        assert!(at("Anlage 1") < at("Zeile 1"), "{page:?}");
        assert!(at("Zeile 1") < at("Zeile 6 …"), "{page:?}");
        assert!(!page.contains("Zeile 7"), "{page:?}");
    }

    #[test]
    fn documents_with_long_notes_fill_the_table_before_it_continues() {
        let empty = report(Made::Exported(date(20, 11)), YearState::Open, 0);
        let pages_for =
            |count| pages_with_appendix(&empty, &appendix_of(noted_documents(count, 6)));
        let overflow = (2..=40)
            .find(|&count| pages_for(count).len() > 2)
            .expect("a count of documents that overflows the table");

        assert_eq!(pages_for(overflow - 1).len(), 2);
        assert_eq!(pages_for(overflow).len(), 3);
    }

    #[test]
    fn a_document_whose_note_does_not_fit_moves_whole_to_the_continued_group() {
        let empty = report(Made::Exported(date(20, 11)), YearState::Open, 0);
        let pages_for =
            |count| pages_with_appendix(&empty, &appendix_of(noted_documents(count, 2)));
        let overflow = (2..=60)
            .find(|&count| pages_for(count).len() > 2)
            .expect("a count of documents that overflows the table");

        let pages = pages_for(overflow);

        assert_eq!(pages.len(), 3);
        assert!(
            pages[1].contains(&format!("Anlage {}", overflow - 1)),
            "{:?}",
            pages[1]
        );
        assert!(
            !pages[1].contains(&format!("Anlage {overflow}")),
            "{:?}",
            pages[1]
        );
        assert!(!pages[1].contains("Fortsetzung"), "{:?}", pages[1]);
        let continued = &pages[2];
        assert!(
            has_words(continued, "Weitere Dokumente (Fortsetzung)"),
            "{continued:?}"
        );
        for head in ["Datum", "Beschreibung", "Beleg", "Seite"] {
            assert!(has_words(continued, head), "{head}: {continued:?}");
        }
        let name = format!("Anlage {overflow}");
        let title = continued.find(&name).expect("the moved document");
        let note = continued.find("Zeile 1").expect("its note");
        assert!(title < note, "{continued:?}");
        assert_eq!(last_word(continued, &name), (100 + overflow).to_string());
    }

    #[test]
    fn the_same_report_gives_the_same_bytes() {
        let long = report(Made::Closing(date(13, 11)), YearState::Open, 60);

        assert_eq!(pdf(&long, Some(&owner())), pdf(&long, Some(&owner())));
    }

    #[test]
    fn the_bytes_are_a_pdf_that_opens() {
        let bytes = pdf(&open_report(), None);

        assert!(bytes.starts_with(b"%PDF"));
        assert_eq!(Pdf::from_bytes(&bytes).unwrap().page_count(), 2);
    }
}

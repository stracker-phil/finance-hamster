//! The tax year report as a PDF (ADR 0085), for Export Tax Year and for the snapshot taken on closing.

pub mod bundle;
mod layout;
pub mod model;

pub use model::{Made, Report, build};

use crate::platform::pdf::write;

/// The report's PDF; `identity` is the owner's name and tax number line, when set.
pub fn pdf(report: &Report, identity: Option<&str>) -> Vec<u8> {
    write::write_sheets(&layout::pages(report, identity, None))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::model::{Proof, ReportKennzahl, ReportRow};
    use super::*;
    use crate::platform::pdf::Pdf;
    use crate::taxyears::YearState;

    const IDENTITY: &str = "Mira Beispiel · Steuernummer 00 000/0000";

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
        }
    }

    fn kennzahl(kz: &str, name: &str, copy: &str, rows: Vec<ReportRow>) -> ReportKennzahl {
        ReportKennzahl {
            kz: kz.into(),
            name: name.into(),
            copy: copy.into(),
            reported: false,
            hint: None,
            rows,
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
                kennzahl("727", "Fees", "0,00", vec![]),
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

    #[test]
    fn an_exported_open_year_is_marked_preliminary_on_the_cover_and_every_footer() {
        let pages = pages_of(&pdf(&open_report(), None));

        assert!(has_words(&pages[0], "VORLÄUFIG"), "{:?}", pages[0]);
        assert!(pages[0].contains("Exportiert am 20.11.2026"));
        for page in &pages {
            assert!(
                has_words(
                    page,
                    "Arbeitnehmerveranlagung 2026 · Werbungskosten · VORLÄUFIG"
                ),
                "{page:?}"
            );
        }
    }

    #[test]
    fn the_footer_of_a_final_report_has_no_preliminary_mark() {
        let closing = report(Made::Closing(date(13, 11)), YearState::Open, 1);

        let pages = pages_of(&pdf(&closing, None));

        for page in &pages {
            assert!(
                has_words(page, "Arbeitnehmerveranlagung 2026 · Werbungskosten"),
                "{page:?}"
            );
            assert!(!page.contains("VORLÄUFIG"), "{page:?}");
        }
    }

    #[test]
    fn the_cover_opens_with_the_date_and_ruleset_then_the_headline_and_the_form() {
        let pages = pages_of(&pdf(&open_report(), Some(IDENTITY)));
        let lines: Vec<&str> = pages[0].lines().collect();
        let at = |text: &str| {
            lines
                .iter()
                .position(|l| has_words(l, text))
                .unwrap_or_else(|| panic!("{text}: {:?}", pages[0]))
        };

        let order = [
            at("Exportiert am 20.11.2026"),
            at("Regelwerk 2026 v1"),
            at("Arbeitnehmerveranlagung 2026"),
            at("Werbungskosten · Formular L1"),
            at("Mira Beispiel"),
            at("Steuernummer 00 000/0000"),
            at("Kennzahlen für FinanzOnline"),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    }

    #[test]
    fn the_name_and_the_tax_number_are_on_separate_lines() {
        let pages = pages_of(&pdf(&open_report(), Some(IDENTITY)));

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
    fn a_closing_snapshot_names_the_closing_date_and_is_not_preliminary() {
        let closing = report(Made::Closing(date(13, 11)), YearState::Open, 1);

        let pages = pages_of(&pdf(&closing, None));

        assert!(
            pages[0].contains("Abgeschlossen am 13.11.2026"),
            "{:?}",
            pages[0]
        );
        assert!(pages.iter().all(|p| !p.contains("VORLÄUFIG")), "{pages:?}");
    }

    #[test]
    fn an_export_of_a_closed_year_says_so_and_is_not_preliminary() {
        let closed = report(Made::Exported(date(20, 11)), YearState::Closed, 1);

        let pages = pages_of(&pdf(&closed, None));

        assert!(
            pages[0].contains("Steuerjahr abgeschlossen"),
            "{:?}",
            pages[0]
        );
        assert!(pages[0].contains("Exportiert am 20.11.2026"));
        assert!(pages.iter().all(|p| !p.contains("VORLÄUFIG")), "{pages:?}");
    }

    #[test]
    fn a_year_without_rows_is_one_page_without_the_detail_list() {
        let empty = report(Made::Exported(date(20, 11)), YearState::Open, 0);

        let pages = pages_of(&pdf(&empty, None));

        assert_eq!(pages.len(), 1);
        assert!(pages[0].contains("Seite 1 von 1"), "{:?}", pages[0]);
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
            let footer = format!("Seite {} von {count}", i + 1);
            assert!(page.contains(&footer), "{footer}: {page:?}");
        }
        assert!(pages[count - 1].contains("Fachbuch 120"));
    }

    #[test]
    fn the_identity_line_is_printed_only_when_given() {
        let with = pages_of(&pdf(&open_report(), Some(IDENTITY)));
        let without = pages_of(&pdf(&open_report(), None));

        assert!(has_words(&with[0], "Mira Beispiel"), "{:?}", with[0]);
        assert!(
            has_words(&with[0], "Steuernummer 00 000/0000"),
            "{:?}",
            with[0]
        );
        assert!(!without[0].contains("Mira Beispiel"));
        assert!(!without[0].contains("Steuernummer"));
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

    fn entries(count: usize) -> Vec<layout::AppendixEntry> {
        (1..=count)
            .map(|n| layout::AppendixEntry {
                label: format!("B{n} · KZ 720 · Fachbuch {n}"),
                note: None,
                first_page: 100 + n,
            })
            .collect()
    }

    /// `count` entries that each carry a note of `lines` short lines, `Zeile 1`, `Zeile 2`, ….
    fn noted_entries(count: usize, lines: usize) -> Vec<layout::AppendixEntry> {
        let note = (1..=lines)
            .map(|n| format!("Zeile {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        entries(count)
            .into_iter()
            .map(|entry| layout::AppendixEntry {
                note: Some(note.clone()),
                ..entry
            })
            .collect()
    }

    fn pages_with_appendix(report: &Report, entries: &[layout::AppendixEntry]) -> Vec<String> {
        pages_of(&write::write_sheets(&layout::pages(
            report,
            None,
            Some(entries),
        )))
    }

    #[test]
    fn the_appendix_index_lists_each_document_with_its_first_page_after_the_report() {
        let pages = pages_with_appendix(&open_report(), &entries(2));

        assert_eq!(pages.len(), 3);
        for expected in [
            "Anhang",
            "Dokument",
            "ab Seite",
            "B1 · KZ 720 · Fachbuch 1",
            "B2 · KZ 720 · Fachbuch 2",
            "Seite 3 von 3",
        ] {
            assert!(pages[2].contains(expected), "{expected}: {:?}", pages[2]);
        }
        let row = |label: &str| {
            pages[2]
                .lines()
                .find(|l| l.contains(label))
                .and_then(|l| l.split_whitespace().last())
                .unwrap_or_default()
                .to_string()
        };
        assert_eq!(row("Fachbuch 1"), "101");
        assert_eq!(row("Fachbuch 2"), "102");
        assert!(!pages[2].contains("Fortsetzung"));
    }

    #[test]
    fn without_an_appendix_the_report_ends_with_its_details() {
        let without = pages_of(&write::write_sheets(&layout::pages(
            &open_report(),
            None,
            None,
        )));

        assert_eq!(without.len(), 2);
        assert!(without.iter().all(|p| !p.contains("Anhang")));
    }

    #[test]
    fn forty_entries_fit_one_index_page_and_more_continue_on_further_ones() {
        for (count, index_pages) in [(1, 1), (40, 1), (41, 2), (80, 2), (81, 3)] {
            let pages = pages_with_appendix(&open_report(), &entries(count));

            assert_eq!(pages.len(), 2 + index_pages, "{count} entries");
            assert!(pages[2].contains("Anhang"), "{count}");
            assert!(!pages[2].contains("Fortsetzung"), "{count}");
            for page in &pages[3..] {
                assert!(has_words(page, "Anhang (Fortsetzung)"), "{count}: {page:?}");
            }
        }
    }

    #[test]
    fn the_continued_index_page_lists_the_entries_after_the_fortieth() {
        let pages = pages_with_appendix(&open_report(), &entries(41));

        assert!(pages[2].contains("Fachbuch 40"), "{:?}", pages[2]);
        assert!(!pages[2].contains("Fachbuch 41"), "{:?}", pages[2]);
        assert!(
            has_words(&pages[3], "B41 · KZ 720 · Fachbuch 41"),
            "{:?}",
            pages[3]
        );
        assert!(has_words(&pages[3], "141"), "{:?}", pages[3]);
        assert!(has_words(&pages[3], "Seite 4 von 4"), "{:?}", pages[3]);
    }

    #[test]
    fn a_note_is_printed_line_by_line_under_its_entry_label() {
        let mut list = entries(2);
        list[0].note = Some("Quittung\nStromrechnung".into());

        let page = pages_with_appendix(&open_report(), &list).remove(2);

        let at = |text: &str| {
            page.find(text)
                .unwrap_or_else(|| panic!("{text}: {page:?}"))
        };
        assert!(at("Fachbuch 1") < at("Quittung"), "{page:?}");
        assert!(at("Quittung") < at("Stromrechnung"), "{page:?}");
        assert!(at("Stromrechnung") < at("Fachbuch 2"), "{page:?}");
    }

    #[test]
    fn a_note_is_capped_at_six_lines_ending_in_an_ellipsis() {
        let page = pages_with_appendix(&open_report(), &noted_entries(1, 10)).remove(2);

        for shown in ["Zeile 1", "Zeile 5", "Zeile 6 …"] {
            assert!(page.contains(shown), "{shown}: {page:?}");
        }
        assert!(!page.contains("Zeile 7"), "{page:?}");
    }

    #[test]
    fn an_entry_takes_one_index_line_plus_its_note_lines() {
        for (count, lines, index_pages) in [(10, 3, 1), (11, 3, 2), (5, 6, 1), (6, 6, 2)] {
            let pages = pages_with_appendix(&open_report(), &noted_entries(count, lines));

            assert_eq!(
                pages.len(),
                2 + index_pages,
                "{count} entries with {lines} note lines"
            );
        }
    }

    #[test]
    fn an_entry_whose_note_does_not_fit_moves_whole_to_the_continuation_page() {
        let pages = pages_with_appendix(&open_report(), &noted_entries(14, 2));

        assert_eq!(pages.len(), 4);
        assert!(pages[2].contains("Fachbuch 13"), "{:?}", pages[2]);
        assert!(!pages[2].contains("Fachbuch 14"), "{:?}", pages[2]);
        assert!(
            has_words(&pages[3], "Anhang (Fortsetzung)"),
            "{:?}",
            pages[3]
        );
        let continued = &pages[3];
        let label = continued.find("Fachbuch 14").expect("entry 14");
        let note = continued.find("Zeile 1").expect("its note");
        assert!(label < note, "{continued:?}");
        assert!(has_words(continued, "114"), "{continued:?}");
    }

    #[test]
    fn the_same_report_gives_the_same_bytes() {
        let long = report(Made::Closing(date(13, 11)), YearState::Open, 60);

        assert_eq!(pdf(&long, Some(IDENTITY)), pdf(&long, Some(IDENTITY)));
    }

    #[test]
    fn the_bytes_are_a_pdf_that_opens() {
        let bytes = pdf(&open_report(), None);

        assert!(bytes.starts_with(b"%PDF"));
        assert_eq!(Pdf::from_bytes(&bytes).unwrap().page_count(), 2);
    }
}

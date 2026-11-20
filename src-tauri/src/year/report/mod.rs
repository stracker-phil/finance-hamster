//! The tax year report as a PDF (ADR 0085), for Export Tax Year and for the snapshot taken on closing.

mod layout;
pub mod model;

pub use model::{Made, Report, build};

use crate::platform::pdf::write;

/// The report's PDF; `identity` is the owner's name and tax number line, when set.
pub fn pdf(report: &Report, identity: Option<&str>) -> Vec<u8> {
    write::write_sheets(&layout::pages(report, identity))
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
            "Werbungskosten 2026",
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

        assert!(pages[0].contains("VORLÄUFIG"), "{:?}", pages[0]);
        assert!(pages[0].contains("Exportiert am 20.11.2026"));
        for page in &pages {
            assert!(page.contains("Werbungskosten 2026 · VORLÄUFIG"), "{page:?}");
        }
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
            assert!(pages[1].contains(expected), "{expected}: {:?}", pages[1]);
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

        assert!(with[0].contains(IDENTITY), "{:?}", with[0]);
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

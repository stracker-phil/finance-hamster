//! A tax year's notes as A4 pages (ADR 0100): their Markdown with headings, paragraphs, lists, todos, tables
//! (ADR 0104), bold, italic, underline (`<u>…</u>`), inline code and links, wrapped to the page.

mod blocks;
mod place;
mod table;

use pulldown_cmark::{Event, Parser};

use self::blocks::{OPTIONS, pieces};
use self::place::{Pages, place};
use super::Numbering;
use super::layout::footers;
use crate::platform::pdf::write::{self, A4_HEIGHT, Font, Sheet};
use crate::settings::ReportOwner;

const LEFT: f32 = 50.0;
const RIGHT: f32 = 545.0;
const TOP: f32 = A4_HEIGHT - 56.0;
const BOTTOM: f32 = 60.0;
const BODY: f32 = 10.0;
const LEADING: f32 = 1.4;
const INDENT: f32 = 16.0;
const BLOCK_GAP: f32 = 6.0;
const BOX: f32 = 7.0;
/// Space above a heading, per point of its size.
const HEADING_GAP: f32 = 0.9;
const ITEM_GAP: f32 = 3.0;
const NESTED_ITEM_GAP: f32 = 2.0;
/// How far below the baseline an underline runs.
const UNDERLINE_DROP: f32 = 1.5;

/// Splits `markdown` at its first rule (ADR 0103): above for the report's cover, below for the notes' own pages.
pub(super) fn split(markdown: &str) -> (&str, &str) {
    Parser::new_ext(markdown, OPTIONS)
        .into_offset_iter()
        .find(|(event, _)| matches!(event, Event::Rule))
        .map_or((markdown, ""), |(_, at)| {
            (&markdown[..at.start], &markdown[at.end..])
        })
}

/// Lays out `markdown` from `y` on the last of `sheets`, onto new pages below `bottom`; returns where it ends.
pub(super) fn flow(sheets: &mut Vec<Sheet>, y: f32, markdown: &str, bottom: f32) -> f32 {
    let mut p = Pages {
        sheets: std::mem::take(sheets),
        y,
        bottom,
    };
    for piece in pieces(markdown) {
        place(&mut p, &piece);
    }
    *sheets = p.sheets;
    p.y
}

/// The notes of `year` as a PDF, headed "Notizen <year>", with `owner` in the footers; they count the notes' own
/// pages without `numbering`.
pub fn pdf(
    year: i32,
    markdown: &str,
    owner: &ReportOwner,
    numbering: Option<Numbering>,
) -> Vec<u8> {
    let mut p = Pages {
        sheets: vec![Sheet::default()],
        y: TOP,
        bottom: BOTTOM,
    };
    p.run(LEFT, 14.0, Font::HelveticaBold, &format!("Notizen {year}"));
    p.y -= 10.0;
    for piece in pieces(markdown) {
        place(&mut p, &piece);
    }
    footers(&mut p.sheets, &format!("Notizen {year}"), owner, numbering);
    write::write_sheets(&p.sheets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::pdf::Pdf;
    use crate::platform::pdf::metrics::width;
    use crate::platform::pdf::write::Run;

    fn pages_of(markdown: &str) -> Vec<String> {
        pages_with(markdown, &ReportOwner::default(), None)
    }

    fn pages_with(
        markdown: &str,
        owner: &ReportOwner,
        numbering: Option<Numbering>,
    ) -> Vec<String> {
        Pdf::from_bytes(&pdf(2026, markdown, owner, numbering))
            .unwrap()
            .text_pages()
            .unwrap()
            .into_iter()
            .map(|lines| lines.join("\n"))
            .collect()
    }

    fn words_of(markdown: &str) -> Vec<String> {
        pages_of(markdown)
            .iter()
            .flat_map(|page| {
                page.split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn count(words: &[String], word: &str) -> usize {
        words.iter().filter(|w| *w == word).count()
    }

    fn position(words: &[String], word: &str) -> usize {
        words
            .iter()
            .position(|w| w == word)
            .unwrap_or_else(|| panic!("no {word:?} in {words:?}"))
    }

    #[test]
    fn empty_notes_give_one_page_headed_with_the_year_and_footed_with_its_number() {
        let pages = pages_of("");

        assert_eq!(pages.len(), 1);
        assert!(pages[0].contains("Notizen 2026"), "{:?}", pages[0]);
        assert!(
            pages[0]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("1 von 1"),
            "{:?}",
            pages[0]
        );
        assert!(!pages[0].contains("Seite"), "{:?}", pages[0]);
    }

    #[test]
    fn the_footer_names_the_owner_before_the_notes_own_page_number() {
        let owner = ReportOwner {
            name: "Max Muster".into(),
            tax_number: "00 000/0000".into(),
            sv_number: "1234 010180".into(),
        };

        let pages = pages_with("Text", &owner, None);

        let page = pages[0].split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            page.contains("Max Muster · Steuernr 00 000/0000 · SV-Nr 1234 010180 · 1 von 1"),
            "{page:?}"
        );
    }

    #[test]
    fn a_numbering_continues_the_page_numbers_of_the_whole_pdf() {
        let text = (1..=50)
            .map(|n| format!("Absatz{n}"))
            .collect::<Vec<_>>()
            .join("\n\n");

        let pages = pages_with(
            &text,
            &ReportOwner::default(),
            Some(Numbering {
                first: 9,
                total: 12,
            }),
        );

        assert_eq!(pages.len(), 2);
        assert!(
            pages[0]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("9 von 12"),
            "{:?}",
            pages[0]
        );
        assert!(
            pages[1]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("10 von 12"),
            "{:?}",
            pages[1]
        );
    }

    #[test]
    fn headings_and_paragraph_words_are_shown() {
        let words = words_of("# Belege sammeln\n\nDie Rechnung fehlt noch.\n\n## Telefon");

        for word in [
            "Belege", "sammeln", "Die", "Rechnung", "fehlt", "noch.", "Telefon",
        ] {
            assert_eq!(count(&words, word), 1, "{word}");
        }
        assert!(position(&words, "Belege") < position(&words, "Rechnung"));
        assert!(position(&words, "Rechnung") < position(&words, "Telefon"));
    }

    #[test]
    fn bullets_and_numbers_mark_their_items() {
        let words = words_of("- Buch\n- Stift\n\n1. Erster\n2. Zweiter");

        assert_eq!(count(&words, "•"), 2);
        assert_eq!(count(&words, "1."), 1);
        assert_eq!(count(&words, "2."), 1);
        for word in ["Buch", "Stift", "Erster", "Zweiter"] {
            assert_eq!(count(&words, word), 1, "{word}");
        }
        assert!(position(&words, "•") < position(&words, "Buch"));
        assert!(position(&words, "1.") < position(&words, "Erster"));
    }

    #[test]
    fn nested_list_items_are_shown_after_their_parent() {
        let words = words_of("- Oben\n  - Unten\n- Zweit");

        assert_eq!(count(&words, "•"), 3);
        assert!(position(&words, "Oben") < position(&words, "Unten"));
        assert!(position(&words, "Unten") < position(&words, "Zweit"));
    }

    #[test]
    fn todos_show_their_text_and_draw_their_boxes_without_text() {
        let pages = pages_of("- [ ] offen\n- [x] erledigt");

        let words = words_of("- [ ] offen\n- [x] erledigt");
        assert_eq!(count(&words, "offen"), 1);
        assert_eq!(count(&words, "erledigt"), 1);
        assert!(!pages[0].contains('['), "{:?}", pages[0]);
        assert!(!pages[0].contains('•'), "{:?}", pages[0]);
    }

    #[test]
    fn a_link_whose_text_differs_from_its_target_is_followed_by_the_target() {
        let words = words_of("Siehe [Doku](https://example.com/x) dazu");

        assert_eq!(
            words[position(&words, "Siehe")..position(&words, "dazu") + 1],
            ["Siehe", "Doku", "(https://example.com/x)", "dazu"]
        );
    }

    #[test]
    fn a_link_whose_text_is_its_target_is_not_repeated() {
        let pages = pages_of("[https://example.com/x](https://example.com/x)");

        assert_eq!(
            pages[0].matches("https://example.com/x").count(),
            1,
            "{:?}",
            pages[0]
        );
    }

    #[test]
    fn emphasis_underline_and_code_show_as_plain_words_without_their_markup() {
        let pages = pages_of("Ein **fett** und *kursiv* und <u>unter</u> und `code` Wort");

        let words = words_of("Ein **fett** und *kursiv* und <u>unter</u> und `code` Wort");
        assert_eq!(
            words[position(&words, "Ein")..position(&words, "Wort") + 1],
            [
                "Ein", "fett", "und", "kursiv", "und", "unter", "und", "code", "Wort"
            ]
        );
        for markup in ["*", "<u>", "</u>", "`"] {
            assert!(!pages[0].contains(markup), "{markup}: {:?}", pages[0]);
        }
    }

    #[test]
    fn long_paragraphs_wrap_onto_several_lines_without_losing_words() {
        let text = vec!["Wort"; 120].join(" ");

        let pages = pages_of(&text);

        assert_eq!(pages.len(), 1);
        let lines: Vec<&str> = pages[0].lines().filter(|l| l.contains("Wort")).collect();
        assert!(lines.len() > 1, "{lines:?}");
        assert_eq!(pages[0].matches("Wort").count(), 120);
    }

    #[test]
    fn a_hard_line_break_starts_a_new_line() {
        let pages = pages_of("Erste Zeile  \nZweite Zeile");

        let lines: Vec<&str> = pages[0].lines().collect();
        let line_of = |word: &str| lines.iter().position(|l| l.contains(word)).unwrap();
        assert!(line_of("Erste") < line_of("Zweite"), "{lines:?}");
    }

    #[test]
    fn the_first_horizontal_rule_splits_the_notes_into_cover_and_rest() {
        for (markdown, above, below) in [
            ("Oben\n\n---\n\nUnten", "Oben", "Unten"),
            ("---\n\nNur unten", "", "Nur unten"),
            ("Oben\n\n***\n\nUnten", "Oben", "Unten"),
            ("Oben\n\n___\n\nUnten", "Oben", "Unten"),
            (
                "Oben\n\n---\n\nMitte\n\n---\n\nEnde",
                "Oben",
                "Mitte\n\n---\n\nEnde",
            ),
            ("Oben\n\n---", "Oben", ""),
        ] {
            let (cover, rest) = split(markdown);
            assert_eq!((cover.trim(), rest.trim()), (above, below), "{markdown:?}");
        }
    }

    #[test]
    fn notes_without_a_rule_are_all_cover() {
        for markdown in [
            "",
            "Nur ein Absatz",
            "Titel\n---\n\nText",
            "Titel\n=====\n\nText",
            "```\n---\n```",
        ] {
            assert_eq!(split(markdown), (markdown, ""), "{markdown:?}");
        }
    }

    #[test]
    fn very_long_notes_continue_on_a_second_page_with_numbered_footers() {
        let text = (1..=50)
            .map(|n| format!("Absatz{n}"))
            .collect::<Vec<_>>()
            .join("\n\n");

        let pages = pages_of(&text);

        assert_eq!(pages.len(), 2);
        assert!(
            pages[0]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("1 von 2"),
            "{:?}",
            pages[0]
        );
        assert!(
            pages[1]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("2 von 2"),
            "{:?}",
            pages[1]
        );
        assert_eq!(
            pages[1].matches("Notizen 2026").count(),
            1,
            "{:?}",
            pages[1]
        );
        assert!(pages[0].contains("Absatz1"), "{:?}", pages[0]);
        assert!(!pages[0].contains("Absatz50"), "{:?}", pages[0]);
        assert!(pages[1].contains("Absatz50"), "{:?}", pages[1]);
    }

    fn flowed(markdown: &str) -> (Vec<Sheet>, f32) {
        let mut sheets = vec![Sheet::default()];
        let y = flow(&mut sheets, TOP, markdown, BOTTOM);
        (sheets, y)
    }

    fn runs_of<'a>(sheets: &'a [Sheet], text: &str) -> Vec<&'a Run> {
        sheets
            .iter()
            .flat_map(|sheet| &sheet.runs)
            .filter(|run| run.text == text)
            .collect()
    }

    fn run_of<'a>(sheets: &'a [Sheet], text: &str) -> &'a Run {
        let runs = runs_of(sheets, text);
        assert_eq!(runs.len(), 1, "{text}: {runs:?}");
        runs[0]
    }

    #[test]
    fn a_table_prints_its_head_and_cells_in_order_between_the_text_around_it() {
        let markdown =
            "Vorher\n\n| Posten | Betrag |\n|---|---:|\n| Buch | 12 |\n| Stift | 3 |\n\nNachher";
        let pages = pages_of(markdown);
        let words = words_of(markdown);

        let order = [
            "Vorher", "Posten", "Betrag", "Buch", "12", "Stift", "3", "Nachher",
        ];
        for word in order {
            assert_eq!(count(&words, word), 1, "{word}");
        }
        let positions: Vec<usize> = order.iter().map(|w| position(&words, w)).collect();
        assert!(positions.is_sorted(), "{positions:?}");
        for markup in ["|", "---"] {
            assert!(!pages[0].contains(markup), "{markup}: {:?}", pages[0]);
        }
    }

    #[test]
    fn a_table_spans_the_full_width_with_its_right_aligned_column_ending_at_the_margin() {
        let (sheets, _) = flowed("| Posten | Betrag |\n|---|---:|\n| Buch | 12 |");

        let first = run_of(&sheets, "Posten");
        let head_last = run_of(&sheets, "Betrag");
        let cell_last = run_of(&sheets, "12");
        assert_eq!(first.x, LEFT);
        assert_eq!(first.font, Font::HelveticaBold);
        assert_eq!(cell_last.font, Font::Helvetica);
        let right_edge = |run: &Run| run.x + width(run.font, run.size, &run.text);
        assert!((right_edge(head_last) - RIGHT).abs() < 0.01);
        assert!((right_edge(cell_last) - RIGHT).abs() < 0.01);
    }

    #[test]
    fn a_table_copies_the_kennzahl_tables_sizes_and_row_height() {
        let (sheets, _) = flowed("| Posten | Betrag |\n|---|---:|\n| Buch | 12 |\n| Stift | 3 |");

        assert_eq!(run_of(&sheets, "Posten").size, 9.0);
        assert_eq!(run_of(&sheets, "Buch").size, 9.5);
        assert_eq!(run_of(&sheets, "Stift").size, 9.5);
        let gap = run_of(&sheets, "Buch").y - run_of(&sheets, "Stift").y;
        assert!((gap - 17.0).abs() < 0.01, "{gap}");
        let head_to_first = run_of(&sheets, "Posten").y - run_of(&sheets, "Buch").y;
        assert!(head_to_first > 17.0, "{head_to_first}");
    }

    #[test]
    fn the_head_band_reaches_four_points_past_each_margin() {
        let (sheets, _) = flowed("| Posten | Betrag |\n|---|---:|\n| Buch | 12 |");

        let fills = &sheets[0].fills;
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].x, LEFT - 4.0);
        assert_eq!(fills[0].width, RIGHT - LEFT + 8.0);
        assert_eq!(fills[0].height, 18.0);
    }

    #[test]
    fn a_cell_too_long_for_its_column_wraps_within_its_row() {
        let long = vec!["lang"; 60].join(" ");
        let markdown = format!("| Text | Rest |\n|---|---|\n| {long} | oben |\n| Ende | unten |");

        let (sheets, _) = flowed(&markdown);

        let lang = runs_of(&sheets, "lang");
        assert_eq!(lang.len(), 60);
        let mut lines: Vec<f32> = lang.iter().map(|run| run.y).collect();
        lines.dedup();
        assert!(lines.len() > 1, "{lines:?}");
        let top_line = lines.iter().copied().fold(f32::MIN, f32::max);
        let bottom_line = lines.iter().copied().fold(f32::MAX, f32::min);
        assert_eq!(run_of(&sheets, "oben").y, top_line);
        assert!(run_of(&sheets, "Ende").y < bottom_line);
        assert!(run_of(&sheets, "unten").y < bottom_line);
        for run in lang {
            assert!(run.x + width(run.font, run.size, &run.text) <= RIGHT + 0.01);
        }
    }

    #[test]
    fn a_long_table_continues_on_the_next_page_and_repeats_its_head() {
        let rows: String = (1..=50).map(|n| format!("| Zeile{n} | {n} |\n")).collect();
        let markdown = format!("| Name | Wert |\n|---|---|\n{rows}");

        let pages = pages_of(&markdown);

        assert_eq!(pages.len(), 2);
        for (i, page) in pages.iter().enumerate() {
            assert_eq!(page.matches("Name").count(), 1, "page {i}: {page:?}");
        }
        assert!(pages[0].contains("Zeile1"), "{:?}", pages[0]);
        assert!(!pages[0].contains("Zeile50"), "{:?}", pages[0]);
        assert!(pages[1].contains("Zeile50"), "{:?}", pages[1]);
    }

    #[test]
    fn styles_and_links_inside_cells_still_print() {
        let (sheets, _) = flowed(
            "| Art | Wert |\n|---|---|\n| **fett** und *kursiv* | [Doku](https://example.com/x) |",
        );

        assert_eq!(run_of(&sheets, "fett").font, Font::HelveticaBold);
        assert_eq!(run_of(&sheets, "kursiv").font, Font::HelveticaOblique);
        assert_eq!(run_of(&sheets, "Doku").font, Font::Helvetica);
        assert_eq!(
            run_of(&sheets, "(https://example.com/x)").font,
            Font::Helvetica
        );
    }

    #[test]
    fn a_table_on_the_cover_moves_the_flow_down_and_keeps_its_page() {
        let (sheets, y) = flowed("| Kennzahl | Betrag |\n|---|---:|\n| 717 | 120 |");

        assert_eq!(sheets.len(), 1);
        assert!(y < TOP, "{y}");
        assert!(y > BOTTOM, "{y}");
        assert_eq!(run_of(&sheets, "Kennzahl").x, LEFT);
        assert_eq!(run_of(&sheets, "717").x, LEFT);
    }
}

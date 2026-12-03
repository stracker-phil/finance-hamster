//! A tax year's notes as A4 pages (ADR 0100): their Markdown with headings, paragraphs, lists, todos, bold,
//! italic, underline (`<u>…</u>`), inline code and links, wrapped to the page.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::platform::pdf::metrics::width;
use crate::platform::pdf::write::{self, A4_HEIGHT, Font, Run, Sheet, Stroke};

const LEFT: f32 = 50.0;
const RIGHT: f32 = 545.0;
const TOP: f32 = A4_HEIGHT - 56.0;
const BOTTOM: f32 = 60.0;
const FOOTER: f32 = 36.0;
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

#[derive(Clone, Copy, Default, PartialEq)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    code: bool,
}

impl Style {
    fn font(self) -> Font {
        match (self.code, self.bold, self.italic) {
            (true, true, _) => Font::CourierBold,
            (true, false, _) => Font::Courier,
            (false, true, true) => Font::HelveticaBoldOblique,
            (false, true, false) => Font::HelveticaBold,
            (false, false, true) => Font::HelveticaOblique,
            (false, false, false) => Font::Helvetica,
        }
    }
}

/// What a block starts with at its left edge.
#[derive(Clone, PartialEq)]
enum Marker {
    None,
    Text(String),
    Task(bool),
    /// The block is a horizontal rule.
    Rule,
}

/// A paragraph, heading or list item: its words with their style, and where it starts.
struct Block {
    size: f32,
    indent: f32,
    marker: Marker,
    /// Words and the line breaks the text asks for (`None`).
    words: Vec<Option<(String, Style)>>,
    gap_before: f32,
}

/// A link whose text is open: its target and where its text starts in the block's words.
struct OpenLink {
    url: String,
    from: usize,
}

/// Collects the blocks while the parser walks the Markdown.
#[derive(Default)]
struct Blocks {
    done: Vec<Block>,
    current: Option<Block>,
    style: Style,
    in_heading: bool,
    /// Each open list: the next number, or None for bullets.
    lists: Vec<Option<u64>>,
    link: Option<OpenLink>,
}

impl Blocks {
    fn start(&mut self, size: f32, indent: f32, marker: Marker, gap_before: f32) {
        self.flush();
        self.current = Some(Block {
            size,
            indent,
            marker,
            words: Vec::new(),
            gap_before,
        });
    }

    fn flush(&mut self) {
        if let Some(block) = self.current.take()
            && (!block.words.is_empty() || block.marker != Marker::None)
        {
            self.done.push(block);
        }
    }

    fn words(&mut self, text: &str, style: Style) {
        let indent = self.lists.len() as f32 * INDENT;
        let block = self.current.get_or_insert_with(|| Block {
            size: BODY,
            indent,
            marker: Marker::None,
            words: Vec::new(),
            gap_before: BLOCK_GAP,
        });
        block.words.extend(
            text.split_whitespace()
                .map(|w| Some((w.to_string(), style))),
        );
    }

    /// The next item's marker: its number in a numbered list, else a bullet.
    fn item_marker(&mut self) -> Marker {
        match self.lists.last_mut() {
            Some(Some(n)) => {
                *n += 1;
                Marker::Text(format!("{}.", *n - 1))
            }
            _ => Marker::Text("•".to_string()),
        }
    }

    /// The words since the open link began, as one text.
    fn link_text(&self, from: usize) -> String {
        self.current.as_ref().map_or_else(String::new, |b| {
            let words = &b.words[from.min(b.words.len())..];
            let words: Vec<&str> = words.iter().flatten().map(|(w, _)| w.as_str()).collect();
            words.join(" ")
        })
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                let size = match level {
                    HeadingLevel::H1 => 16.0,
                    HeadingLevel::H2 => 13.0,
                    _ => 11.0,
                };
                self.start(size, 0.0, Marker::None, size * HEADING_GAP);
                self.in_heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                self.flush();
                self.in_heading = false;
            }
            // A paragraph inside a list item continues the item.
            Event::Start(Tag::Paragraph) => {
                if self.current.as_ref().is_none_or(|b| !b.words.is_empty()) {
                    self.flush();
                }
            }
            Event::End(TagEnd::Paragraph) | Event::End(TagEnd::Item) => self.flush(),
            Event::Start(Tag::List(first)) => {
                self.flush();
                self.lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                self.lists.pop();
            }
            Event::Start(Tag::Item) => {
                let depth = self.lists.len().saturating_sub(1) as f32;
                let marker = self.item_marker();
                let gap = if depth > 0.0 {
                    NESTED_ITEM_GAP
                } else {
                    ITEM_GAP
                };
                self.start(BODY, depth * INDENT, marker, gap);
            }
            Event::TaskListMarker(done) => {
                if let Some(block) = self.current.as_mut() {
                    block.marker = Marker::Task(done);
                }
            }
            Event::Start(Tag::Strong) => self.style.bold = true,
            Event::End(TagEnd::Strong) => self.style.bold = false,
            Event::Start(Tag::Emphasis) => self.style.italic = true,
            Event::End(TagEnd::Emphasis) => self.style.italic = false,
            Event::Start(Tag::Link { dest_url, .. }) => {
                let from = self.current.as_ref().map_or(0, |b| b.words.len());
                self.link = Some(OpenLink {
                    url: dest_url.to_string(),
                    from,
                });
            }
            // Paper can't be clicked: a link whose text isn't its target prints the target after it.
            Event::End(TagEnd::Link) => {
                if let Some(link) = self.link.take()
                    && self.link_text(link.from) != link.url
                {
                    self.words(&format!("({})", link.url), Style::default());
                }
            }
            Event::InlineHtml(html) | Event::Html(html) => match html.trim() {
                "<u>" => self.style.underline = true,
                "</u>" => self.style.underline = false,
                _ => {}
            },
            Event::Code(code) => {
                let style = Style {
                    code: true,
                    ..self.style
                };
                self.words(&code, style);
            }
            Event::Text(text) => {
                let style = Style {
                    bold: self.style.bold || self.in_heading,
                    ..self.style
                };
                self.words(&text, style);
            }
            Event::HardBreak => {
                if let Some(block) = self.current.as_mut() {
                    block.words.push(None);
                }
            }
            Event::Rule => {
                self.start(BODY, 0.0, Marker::Rule, BLOCK_GAP);
                self.flush();
            }
            _ => {}
        }
    }
}

fn blocks(markdown: &str) -> Vec<Block> {
    let mut blocks = Blocks::default();
    for event in Parser::new_ext(markdown, Options::ENABLE_TASKLISTS) {
        blocks.event(event);
    }
    blocks.flush();
    blocks.done
}

/// Fills pages top to bottom, down to `bottom`.
struct Pages {
    sheets: Vec<Sheet>,
    y: f32,
    bottom: f32,
}

impl Pages {
    fn sheet(&mut self) -> &mut Sheet {
        self.sheets.last_mut().expect("there is always a page")
    }

    /// Moves down to the next line of `height`, on a new page when it doesn't fit.
    fn line(&mut self, height: f32) {
        if self.y - height < self.bottom {
            self.sheets.push(Sheet::default());
            self.y = TOP;
        }
        self.y -= height;
    }

    fn run(&mut self, x: f32, size: f32, font: Font, text: &str) {
        let y = self.y;
        self.sheet().runs.push(Run {
            x,
            y,
            size,
            font,
            text: text.to_string(),
        });
    }

    fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32) {
        self.sheet().strokes.push(Stroke {
            from,
            to,
            width,
            gray: 0.0,
        });
    }

    /// A todo's box with its baseline at the current line, ticked when `done`.
    fn task_box(&mut self, x: f32, done: bool) {
        let (bottom, top) = (self.y - 0.5, self.y - 0.5 + BOX);
        let corners = [(x, bottom), (x + BOX, bottom), (x + BOX, top), (x, top)];
        for i in 0..4 {
            self.stroke(corners[i], corners[(i + 1) % 4], 0.6);
        }
        if done {
            self.stroke((x + 1.5, bottom + 3.5), (x + 3.0, bottom + 1.5), 0.9);
            self.stroke((x + 3.0, bottom + 1.5), (x + 6.0, top - 1.0), 0.9);
        }
    }
}

fn place(p: &mut Pages, block: &Block) {
    p.y -= block.gap_before;
    p.line(block.size * LEADING);
    let x = LEFT + block.indent;
    match &block.marker {
        Marker::None => place_words(p, block, x),
        Marker::Rule => {
            let y = p.y + block.size * 0.35;
            p.stroke((LEFT, y), (RIGHT, y), 0.5);
        }
        Marker::Task(done) => {
            p.task_box(x, *done);
            place_words(p, block, x + INDENT);
        }
        Marker::Text(marker) => {
            p.run(x, block.size, Font::Helvetica, marker);
            place_words(p, block, x + INDENT);
        }
    }
}

/// The block's words from `left`, wrapped at the right margin, starting on the current line.
fn place_words(p: &mut Pages, block: &Block, left: f32) {
    let height = block.size * LEADING;
    let mut x = left;
    for word in &block.words {
        let Some((word, style)) = word else {
            p.line(height);
            x = left;
            continue;
        };
        let font = style.font();
        let wide = width(font, block.size, word);
        if x > left && x + wide > RIGHT {
            p.line(height);
            x = left;
        }
        p.run(x, block.size, font, word);
        if style.underline {
            let y = p.y - UNDERLINE_DROP;
            p.stroke((x, y), (x + wide, y), 0.5);
        }
        x += wide + width(font, block.size, " ");
    }
}

fn footers(sheets: &mut [Sheet], year: i32) {
    let count = sheets.len();
    for (i, sheet) in sheets.iter_mut().enumerate() {
        let right = format!("Seite {} von {count}", i + 1);
        sheet.runs.push(Run {
            x: LEFT,
            y: FOOTER,
            size: 7.5,
            font: Font::Helvetica,
            text: format!("Notizen {year}"),
        });
        sheet.runs.push(Run {
            x: RIGHT - width(Font::Helvetica, 7.5, &right),
            y: FOOTER,
            size: 7.5,
            font: Font::Helvetica,
            text: right,
        });
    }
}

/// Splits `markdown` at its first rule (ADR 0103): above for the report's cover, below for the notes' own pages.
pub(super) fn split(markdown: &str) -> (&str, &str) {
    Parser::new_ext(markdown, Options::ENABLE_TASKLISTS)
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
    for block in blocks(markdown) {
        place(&mut p, &block);
    }
    *sheets = p.sheets;
    p.y
}

/// The notes of `year` as a PDF, headed "Notizen <year>".
pub fn pdf(year: i32, markdown: &str) -> Vec<u8> {
    let mut p = Pages {
        sheets: vec![Sheet::default()],
        y: TOP,
        bottom: BOTTOM,
    };
    p.run(LEFT, 14.0, Font::HelveticaBold, &format!("Notizen {year}"));
    p.y -= 10.0;
    for block in blocks(markdown) {
        place(&mut p, &block);
    }
    footers(&mut p.sheets, year);
    write::write_sheets(&p.sheets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::pdf::Pdf;

    fn pages_of(markdown: &str) -> Vec<String> {
        Pdf::from_bytes(&pdf(2026, markdown))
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
        assert!(pages[0].contains("Seite 1 von 1"), "{:?}", pages[0]);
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
        assert!(pages[0].contains("Seite 1 von 2"), "{:?}", pages[0]);
        assert!(pages[1].contains("Seite 2 von 2"), "{:?}", pages[1]);
        assert!(pages[0].contains("Absatz1"), "{:?}", pages[0]);
        assert!(!pages[0].contains("Absatz50"), "{:?}", pages[0]);
        assert!(pages[1].contains("Absatz50"), "{:?}", pages[1]);
    }
}

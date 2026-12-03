//! The notes' Markdown as blocks to place: paragraphs, headings, list items, rules and tables, each with its
//! words and their style.

use pulldown_cmark::{Alignment, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use super::{BLOCK_GAP, BODY, HEADING_GAP, INDENT, ITEM_GAP, NESTED_ITEM_GAP};
use crate::platform::pdf::metrics::width;
use crate::platform::pdf::write::Font;

/// The Markdown extensions the notes understand.
pub(super) const OPTIONS: Options = Options::ENABLE_TASKLISTS.union(Options::ENABLE_TABLES);

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Style {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
    pub(super) code: bool,
}

impl Style {
    pub(super) fn font(self) -> Font {
        match (self.code, self.bold, self.italic) {
            (true, true, _) => Font::CourierBold,
            (true, false, _) => Font::Courier,
            (false, true, true) => Font::HelveticaBoldOblique,
            (false, true, false) => Font::HelveticaBold,
            (false, false, true) => Font::HelveticaOblique,
            (false, false, false) => Font::Helvetica,
        }
    }

    pub(super) fn space(self, size: f32) -> f32 {
        width(self.font(), size, " ")
    }
}

/// A styled word, or a line break the text asks for (`None`).
pub(super) type Word = Option<(String, Style)>;

/// What a block starts with at its left edge.
#[derive(Clone, PartialEq)]
pub(super) enum Marker {
    None,
    Text(String),
    Task(bool),
    Rule,
}

/// A paragraph, heading or list item: its words with their style, and where it starts.
pub(super) struct Block {
    pub(super) size: f32,
    pub(super) indent: f32,
    pub(super) marker: Marker,
    pub(super) words: Vec<Word>,
    pub(super) gap_before: f32,
}

/// A table's head and rows of cells, with each column's alignment.
pub(super) struct Table {
    pub(super) align: Vec<Alignment>,
    pub(super) head: Vec<Vec<Word>>,
    pub(super) rows: Vec<Vec<Vec<Word>>>,
}

pub(super) enum Piece {
    Text(Block),
    Table(Table),
}

/// A link whose text is open: its target and where its text starts in the words it is added to.
struct OpenLink {
    url: String,
    from: usize,
}

/// Collects the pieces while the parser walks the Markdown.
#[derive(Default)]
struct Blocks {
    done: Vec<Piece>,
    current: Option<Block>,
    style: Style,
    in_heading: bool,
    /// Each open list: the next number, or None for bullets.
    lists: Vec<Option<u64>>,
    link: Option<OpenLink>,
    table: Option<Table>,
    in_table_head: bool,
    row: Vec<Vec<Word>>,
    cell: Option<Vec<Word>>,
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
            self.done.push(Piece::Text(block));
        }
    }

    /// Where words go: the open table cell, else the current block.
    fn target(&mut self) -> &mut Vec<Word> {
        if let Some(cell) = self.cell.as_mut() {
            return cell;
        }
        let indent = self.lists.len() as f32 * INDENT;
        &mut self
            .current
            .get_or_insert_with(|| Block {
                size: BODY,
                indent,
                marker: Marker::None,
                words: Vec::new(),
                gap_before: BLOCK_GAP,
            })
            .words
    }

    fn words(&mut self, text: &str, style: Style) {
        self.target().extend(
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

    fn open_words(&self) -> &[Word] {
        match (&self.cell, &self.current) {
            (Some(cell), _) => cell,
            (None, Some(block)) => &block.words,
            (None, None) => &[],
        }
    }

    /// The words since the open link began, as one text.
    fn link_text(&self, from: usize) -> String {
        let words = self.open_words();
        let words: Vec<&str> = words[from.min(words.len())..]
            .iter()
            .flatten()
            .map(|(w, _)| w.as_str())
            .collect();
        words.join(" ")
    }

    fn table_event(&mut self, event: Event) {
        match event {
            Event::Start(Tag::Table(align)) => {
                self.flush();
                self.table = Some(Table {
                    align,
                    head: Vec::new(),
                    rows: Vec::new(),
                });
            }
            Event::Start(Tag::TableHead) => self.in_table_head = true,
            Event::Start(Tag::TableCell) => self.cell = Some(Vec::new()),
            Event::End(TagEnd::TableCell) => {
                let cell = self.cell.take().unwrap_or_default();
                self.row.push(cell);
            }
            Event::End(TagEnd::TableHead) => {
                self.in_table_head = false;
                let head = std::mem::take(&mut self.row);
                if let Some(table) = self.table.as_mut() {
                    table.head = head;
                }
            }
            Event::End(TagEnd::TableRow) => {
                let row = std::mem::take(&mut self.row);
                if let Some(table) = self.table.as_mut() {
                    table.rows.push(row);
                }
            }
            Event::End(TagEnd::Table) => {
                if let Some(table) = self.table.take() {
                    self.done.push(Piece::Table(table));
                }
            }
            _ => {}
        }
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
            Event::Start(Tag::Table(_) | Tag::TableHead | Tag::TableCell)
            | Event::End(
                TagEnd::TableCell | TagEnd::TableHead | TagEnd::TableRow | TagEnd::Table,
            ) => self.table_event(event),
            Event::Start(Tag::Strong) => self.style.bold = true,
            Event::End(TagEnd::Strong) => self.style.bold = false,
            Event::Start(Tag::Emphasis) => self.style.italic = true,
            Event::End(TagEnd::Emphasis) => self.style.italic = false,
            Event::Start(Tag::Link { dest_url, .. }) => {
                let from = self.open_words().len();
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
                    bold: self.style.bold || self.in_heading || self.in_table_head,
                    ..self.style
                };
                self.words(&text, style);
            }
            Event::HardBreak => {
                if self.cell.is_some() || self.current.is_some() {
                    self.target().push(None);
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

pub(super) fn pieces(markdown: &str) -> Vec<Piece> {
    let mut blocks = Blocks::default();
    for event in Parser::new_ext(markdown, OPTIONS) {
        blocks.event(event);
    }
    blocks.flush();
    blocks.done
}

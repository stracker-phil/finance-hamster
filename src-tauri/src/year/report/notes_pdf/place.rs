//! The notes' pieces on A4 pages: blocks wrapped to the margins, tables across the full width.

use super::blocks::{Block, Marker, Piece, Style};
use super::table;
use super::{BOX, INDENT, LEADING, LEFT, RIGHT, TOP, UNDERLINE_DROP};
use crate::platform::pdf::metrics::width;
use crate::platform::pdf::write::{Fill, Font, Run, Sheet, Stroke};

/// Fills pages top to bottom, down to `bottom`.
pub(super) struct Pages {
    pub(super) sheets: Vec<Sheet>,
    pub(super) y: f32,
    pub(super) bottom: f32,
}

impl Pages {
    fn sheet(&mut self) -> &mut Sheet {
        self.sheets.last_mut().expect("there is always a page")
    }

    pub(super) fn new_page(&mut self) {
        self.sheets.push(Sheet::default());
        self.y = TOP;
    }

    /// Moves down to the next line of `height`, on a new page when it doesn't fit.
    fn line(&mut self, height: f32) {
        if self.y - height < self.bottom {
            self.new_page();
        }
        self.y -= height;
    }

    pub(super) fn run_at(&mut self, x: f32, y: f32, size: f32, font: Font, text: &str) {
        self.sheet().runs.push(Run {
            x,
            y,
            size,
            font,
            text: text.to_string(),
        });
    }

    pub(super) fn run(&mut self, x: f32, size: f32, font: Font, text: &str) {
        self.run_at(x, self.y, size, font, text);
    }

    pub(super) fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32, gray: f32) {
        self.sheet().strokes.push(Stroke {
            from,
            to,
            width,
            gray,
        });
    }

    pub(super) fn fill(&mut self, x: f32, y: f32, width: f32, height: f32, gray: f32) {
        self.sheet().fills.push(Fill {
            x,
            y,
            width,
            height,
            gray,
        });
    }

    /// A word at `x` on the baseline `y`, underlined when its style says so; returns its width.
    pub(super) fn word(&mut self, x: f32, y: f32, size: f32, word: &str, style: Style) -> f32 {
        let font = style.font();
        let wide = width(font, size, word);
        self.run_at(x, y, size, font, word);
        if style.underline {
            let under = y - UNDERLINE_DROP;
            self.stroke((x, under), (x + wide, under), 0.5, 0.0);
        }
        wide
    }

    /// A todo's box with its baseline at the current line, ticked when `done`.
    fn task_box(&mut self, x: f32, done: bool) {
        let (bottom, top) = (self.y - 0.5, self.y - 0.5 + BOX);
        let corners = [(x, bottom), (x + BOX, bottom), (x + BOX, top), (x, top)];
        for i in 0..4 {
            self.stroke(corners[i], corners[(i + 1) % 4], 0.6, 0.0);
        }
        if done {
            self.stroke((x + 1.5, bottom + 3.5), (x + 3.0, bottom + 1.5), 0.9, 0.0);
            self.stroke((x + 3.0, bottom + 1.5), (x + 6.0, top - 1.0), 0.9, 0.0);
        }
    }
}

pub(super) fn place(p: &mut Pages, piece: &Piece) {
    match piece {
        Piece::Text(block) => place_block(p, block),
        Piece::Table(t) => table::place(p, t),
    }
}

fn place_block(p: &mut Pages, block: &Block) {
    p.y -= block.gap_before;
    p.line(block.size * LEADING);
    let x = LEFT + block.indent;
    match &block.marker {
        Marker::None => place_words(p, block, x),
        Marker::Rule => {
            let y = p.y + block.size * 0.35;
            p.stroke((LEFT, y), (RIGHT, y), 0.5, 0.0);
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
        if x > left && x + width(style.font(), block.size, word) > RIGHT {
            p.line(height);
            x = left;
        }
        x += p.word(x, p.y, block.size, word, *style) + style.space(block.size);
    }
}

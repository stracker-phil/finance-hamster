//! A Markdown table across the full width between the margins: columns share the width by their content, a
//! shaded bold head row, light rules between rows, cells wrapped to their column, the head repeated on a new
//! page.

use pulldown_cmark::Alignment;

use super::blocks::{Style, Table, Word};
use super::place::Pages;
use super::{BLOCK_GAP, LEADING, LEFT, RIGHT, TOP};
use crate::platform::pdf::metrics::width;

/// The cover's Kennzahl table's size, so both tables read alike.
const SIZE: f32 = 9.5;
const CELL_PAD: f32 = 5.0;
const ROW_PAD: f32 = 4.0;
const SHADE: f32 = 0.93;
const LIGHT: f32 = 0.85;

type Line = Vec<(String, Style)>;

fn word_width(word: &str, style: Style) -> f32 {
    width(style.font(), SIZE, word)
}

fn line_width<'a>(words: impl Iterator<Item = &'a (String, Style)>) -> f32 {
    let mut total = 0.0;
    for (i, (word, style)) in words.enumerate() {
        if i > 0 {
            total += style.space(SIZE);
        }
        total += word_width(word, *style);
    }
    total
}

/// The cell on one line, or its widest line where it asks for breaks.
fn one_line_width(cell: &[Word]) -> f32 {
    cell.split(Option::is_none)
        .map(|line| line_width(line.iter().flatten()))
        .fold(0.0, f32::max)
}

fn longest_word(cell: &[Word]) -> f32 {
    cell.iter()
        .flatten()
        .map(|(w, s)| word_width(w, *s))
        .fold(0.0, f32::max)
}

/// Columns of `natural` widths, each at least `least` wide, fitted to `total`: in proportion while all fit on
/// one line, else the room beyond the least widths shared by how much more each column would need.
fn fit(natural: &[f32], least: &[f32], total: f32) -> Vec<f32> {
    let (sum_natural, sum_least) = (natural.iter().sum::<f32>(), least.iter().sum::<f32>());
    if sum_natural <= total {
        natural.iter().map(|n| n * total / sum_natural).collect()
    } else if sum_least < total {
        let share = (total - sum_least) / (sum_natural - sum_least);
        least
            .iter()
            .zip(natural)
            .map(|(l, n)| l + (n - l) * share)
            .collect()
    } else {
        least.iter().map(|l| l * total / sum_least).collect()
    }
}

/// Each column's width; together the full width.
fn widths(table: &Table) -> Vec<f32> {
    let rows: Vec<&Vec<Vec<Word>>> = std::iter::once(&table.head).chain(&table.rows).collect();
    let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let per_column = |measure: fn(&[Word]) -> f32| -> Vec<f32> {
        (0..columns)
            .map(|c| {
                rows.iter()
                    .filter_map(|row| row.get(c))
                    .map(|cell| measure(cell))
                    .fold(0.0, f32::max)
                    + 2.0 * CELL_PAD
            })
            .collect()
    };
    fit(
        &per_column(one_line_width),
        &per_column(longest_word),
        RIGHT - LEFT,
    )
}

/// The cell's words in lines no wider than `room`; a word wider than that gets a line of its own.
fn wrap(cell: &[Word], room: f32) -> Vec<Line> {
    let mut lines = vec![Line::new()];
    let mut used = 0.0;
    for word in cell {
        let Some((text, style)) = word else {
            lines.push(Line::new());
            used = 0.0;
            continue;
        };
        let wide = word_width(text, *style);
        if lines.last().is_some_and(|l| !l.is_empty()) && used + wide > room {
            lines.push(Line::new());
            used = 0.0;
        }
        if let Some(line) = lines.last_mut() {
            line.push((text.clone(), *style));
        }
        used += wide + style.space(SIZE);
    }
    lines
}

fn lines_of(row: &[Vec<Word>], widths: &[f32]) -> Vec<Vec<Line>> {
    widths
        .iter()
        .enumerate()
        .map(|(c, w)| {
            row.get(c)
                .map_or_else(Vec::new, |cell| wrap(cell, w - 2.0 * CELL_PAD))
        })
        .collect()
}

fn height(cells: &[Vec<Line>]) -> f32 {
    let lines = cells.iter().map(Vec::len).fold(1, usize::max);
    lines as f32 * SIZE * LEADING + 2.0 * ROW_PAD
}

/// Where a line of `room` width starts in its column.
fn pen_x(align: Option<&Alignment>, left: f32, column: f32, room: f32) -> f32 {
    match align {
        Some(Alignment::Right) => left + column - CELL_PAD - room,
        Some(Alignment::Center) => left + (column - room) / 2.0,
        _ => left + CELL_PAD,
    }
}

/// One row from the current height down; the head row on its shaded band, any other with a rule under it.
fn row(p: &mut Pages, cells: &[Vec<Line>], widths: &[f32], align: &[Alignment], head: bool) {
    let top = p.y;
    let tall = height(cells);
    if head {
        p.fill(LEFT, top - tall, RIGHT - LEFT, tall, SHADE);
    }
    let mut left = LEFT;
    for (c, (lines, column)) in cells.iter().zip(widths).enumerate() {
        for (i, line) in lines.iter().enumerate() {
            let baseline = top - ROW_PAD - SIZE - i as f32 * SIZE * LEADING;
            let mut x = pen_x(align.get(c), left, *column, line_width(line.iter()));
            for (word, style) in line {
                x += p.word(x, baseline, SIZE, word, *style) + style.space(SIZE);
            }
        }
        left += column;
    }
    p.y = top - tall;
    if !head {
        p.stroke((LEFT, p.y), (RIGHT, p.y), 0.5, LIGHT);
    }
}

pub(super) fn place(p: &mut Pages, table: &Table) {
    let widths = widths(table);
    let head = lines_of(&table.head, &widths);
    let rows: Vec<Vec<Vec<Line>>> = table.rows.iter().map(|r| lines_of(r, &widths)).collect();
    p.y -= BLOCK_GAP;
    let first = rows.first().map_or(0.0, |r| height(r));
    if p.y - height(&head) - first < p.bottom && p.y < TOP {
        p.new_page();
    }
    row(p, &head, &widths, &table.align, true);
    for cells in &rows {
        if p.y - height(cells) < p.bottom {
            p.new_page();
            row(p, &head, &widths, &table.align, true);
        }
        row(p, cells, &widths, &table.align, false);
    }
}

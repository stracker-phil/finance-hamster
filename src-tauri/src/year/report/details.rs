//! The Einzelaufstellung: each Kennzahl's rows with their receipt, its note and its payments; in a bundle also
//! each receipt's page and the appended documents, so the table is the bundle's index too.

use std::collections::BTreeMap;

use super::layout::{BOTTOM, LEFT, LIGHT, Pages, RIGHT};
use super::model::{Proof, Report, ReportKennzahl, ReportPayment, ReportRow};
use crate::platform::pdf::metrics::{fit, wrap};
use crate::platform::pdf::write::Font;

/// What a bundle appends after the report, with the bundle page each document starts on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Appendix {
    /// By receipt number.
    pub receipts: BTreeMap<u32, usize>,
    /// The documents no row names: the payslip and the other documents.
    pub documents: Vec<AppendixDocument>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppendixDocument {
    /// `L16`, `A2`
    pub code: String,
    pub date: String,
    pub title: String,
    /// Printed under the title.
    pub note: Option<String>,
    pub first_page: usize,
}

/// Most lines of a note the bundle prints, in the table and in a document's label.
pub const NOTE_LINES: usize = 6;
const ROW: f32 = 14.0;
/// A note's line or a payment under its row: same size and columns as the row, in gray.
const SUB_ROW: f32 = 12.0;
const BODY: f32 = 8.5;

const DATE_X: f32 = LEFT;
const TITLE_X: f32 = LEFT + 56.0;
const DETAIL_X: f32 = LEFT + 230.0;
/// Room kept free left of the amount column's right edge.
const AMOUNT_WIDTH: f32 = 36.0;
/// Payment amounts end here, right-aligned so their digits line up; room for `999.999,99`.
const PAYMENT_RIGHT: f32 = DETAIL_X + 50.0;

/// The right edges of the columns after the details; the page column only in a bundle.
struct Columns {
    amount: f32,
    receipt: f32,
    page: Option<f32>,
}

impl Columns {
    fn for_bundle(bundled: bool) -> Columns {
        if bundled {
            Columns {
                amount: RIGHT - 80.0,
                receipt: RIGHT - 36.0,
                page: Some(RIGHT),
            }
        } else {
            Columns {
                amount: RIGHT - 46.0,
                receipt: RIGHT,
                page: None,
            }
        }
    }
}

pub(super) fn details(p: &mut Pages, report: &Report, appendix: Option<&Appendix>) {
    let columns = Columns::for_bundle(appendix.is_some());
    p.text(LEFT, 14.0, Font::HelveticaBold, "Einzelaufstellung");
    p.down(24.0);
    column_heads(p, &columns);
    p.down(10.0);
    let note_width = columns.amount - AMOUNT_WIDTH - TITLE_X;
    for k in report.kennzahlen.iter().filter(|k| !k.rows.is_empty()) {
        let head = kennzahl_head(k);
        let notes: Vec<Vec<String>> = k
            .rows
            .iter()
            .map(|row| wrapped(receipt_note(report, row), note_width))
            .collect();
        let row_height = |row: &ReportRow, note: &[String]| height(note.len() + row.payments.len());
        let first = k
            .rows
            .first()
            .zip(notes.first())
            .map_or(ROW, |(row, note)| row_height(row, note));
        group(p, &columns, &head, Some(&k.copy), first);
        for (row, note) in k.rows.iter().zip(&notes) {
            // A row moves whole to the next page with its note and payments.
            if !fits(p, row_height(row, note)) {
                continue_group(p, &columns, &head, Some(&k.copy));
            }
            p.down(ROW);
            detail_row(p, &columns, row, note, appendix);
        }
        p.down(4.0);
    }
    if let (Some(appendix), Some(page)) = (appendix, columns.page) {
        documents(p, &columns, page, &appendix.documents);
    }
}

fn kennzahl_head(k: &ReportKennzahl) -> String {
    format!("KZ {} · {}", k.kz, k.name)
}

fn column_heads(p: &mut Pages, columns: &Columns) {
    p.text(DATE_X, 8.0, Font::HelveticaBold, "Datum");
    p.text(TITLE_X, 8.0, Font::HelveticaBold, "Beschreibung");
    p.text(DETAIL_X, 8.0, Font::HelveticaBold, "Details");
    p.right(columns.amount, 8.0, Font::HelveticaBold, "Betrag");
    p.right(columns.receipt, 8.0, Font::HelveticaBold, "Beleg");
    if let Some(page) = columns.page {
        p.right(page, 8.0, Font::HelveticaBold, "Seite");
    }
    p.rule(4.0, 0.0, 0.6);
}

/// Whether `height` more points fit on the page.
fn fits(p: &Pages, height: f32) -> bool {
    p.y - height >= BOTTOM
}

/// A group's head, on a new page unless the head and its first `first` points fit here.
fn group(p: &mut Pages, columns: &Columns, head: &str, total: Option<&str>, first: f32) {
    const HEAD: f32 = 22.0;
    if fits(p, HEAD + first) {
        p.down(HEAD);
    } else {
        new_page(p, columns);
    }
    group_head(p, columns, head, total);
}

fn group_head(p: &mut Pages, columns: &Columns, head: &str, total: Option<&str>) {
    p.band(16.0);
    p.text(LEFT, 9.5, Font::HelveticaBold, head);
    if let Some(total) = total {
        p.right(columns.amount, 9.5, Font::HelveticaBold, total);
    }
}

fn continue_group(p: &mut Pages, columns: &Columns, head: &str, total: Option<&str>) {
    new_page(p, columns);
    group_head(p, columns, &format!("{head} (Fortsetzung)"), total);
}

fn new_page(p: &mut Pages, columns: &Columns) {
    p.new_page();
    column_heads(p, columns);
    p.down(18.0);
}

/// The note of the document that proves `row`.
fn receipt_note<'a>(report: &'a Report, row: &ReportRow) -> Option<&'a str> {
    let Proof::Receipt(number) = row.proof else {
        return None;
    };
    report
        .receipts
        .iter()
        .find(|r| r.number == number)
        .and_then(|r| r.note.as_deref())
}

/// A row's height with `sub_rows` under it.
fn height(sub_rows: usize) -> f32 {
    ROW + sub_rows as f32 * SUB_ROW
}

fn detail_row(
    p: &mut Pages,
    columns: &Columns,
    row: &ReportRow,
    note: &[String],
    appendix: Option<&Appendix>,
) {
    let title = if row.draft {
        format!("{} (Entwurf)", row.title)
    } else {
        row.title.clone()
    };
    p.text(DATE_X, BODY, Font::Helvetica, &row.date);
    p.text(
        TITLE_X,
        BODY,
        Font::Helvetica,
        &fit(Font::Helvetica, BODY, &title, DETAIL_X - TITLE_X - 8.0),
    );
    p.text(
        DETAIL_X,
        BODY,
        Font::Helvetica,
        &fit(
            Font::Helvetica,
            BODY,
            &row.detail,
            columns.amount - DETAIL_X - AMOUNT_WIDTH,
        ),
    );
    p.right(columns.amount, BODY, Font::Helvetica, &row.amount);
    let (proof, first_page) = match row.proof {
        Proof::Receipt(n) => (format!("B{n}"), appendix.and_then(|a| a.receipts.get(&n))),
        Proof::Missing => ("fehlt".to_string(), None),
        Proof::NotNeeded => ("–".to_string(), None),
    };
    p.right(columns.receipt, BODY, Font::Helvetica, &proof);
    if let Some(right) = columns.page {
        let page_cell = first_page.map_or_else(|| "–".to_string(), usize::to_string);
        p.right(right, BODY, Font::Helvetica, &page_cell);
    }
    note_lines(p, note);
    for payment in &row.payments {
        payment_line(p, payment);
    }
    p.rule(4.0, LIGHT, 0.4);
}

fn payment_line(p: &mut Pages, payment: &ReportPayment) {
    p.down(SUB_ROW);
    let paid_on = format!("{} am {}", payment.label, payment.date);
    p.muted(TITLE_X, BODY, Font::Helvetica, &paid_on);
    p.muted_right(PAYMENT_RIGHT, BODY, Font::Helvetica, &payment.amount);
}

fn note_lines(p: &mut Pages, note: &[String]) {
    for line in note {
        p.down(SUB_ROW);
        p.muted(TITLE_X, BODY, Font::Helvetica, line);
    }
}

/// The appended documents no row names, each with its note under it.
fn documents(p: &mut Pages, columns: &Columns, page: f32, documents: &[AppendixDocument]) {
    const HEAD: &str = "Weitere Dokumente";
    let title_width = columns.amount - TITLE_X;
    let notes: Vec<Vec<String>> = documents
        .iter()
        .map(|d| wrapped(d.note.as_deref(), title_width))
        .collect();
    let Some(first) = notes.first() else {
        return;
    };
    group(p, columns, HEAD, None, height(first.len()));
    for (document, note) in documents.iter().zip(&notes) {
        // A document moves whole to the next page with its note.
        if !fits(p, height(note.len())) {
            continue_group(p, columns, HEAD, None);
        }
        p.down(ROW);
        p.text(DATE_X, BODY, Font::Helvetica, &document.date);
        p.text(
            TITLE_X,
            BODY,
            Font::Helvetica,
            &fit(Font::Helvetica, BODY, &document.title, title_width),
        );
        p.right(columns.receipt, BODY, Font::Helvetica, &document.code);
        p.right(
            page,
            BODY,
            Font::Helvetica,
            &document.first_page.to_string(),
        );
        note_lines(p, note);
        p.rule(4.0, LIGHT, 0.4);
    }
}

fn wrapped(note: Option<&str>, width: f32) -> Vec<String> {
    note.map_or_else(Vec::new, |note| {
        wrap(Font::Helvetica, BODY, note, width, NOTE_LINES)
    })
}

//! The report on A4 pages: a cover page with the value to enter per Kennzahl, then the rows behind them as a
//! table grouped by Kennzahl, each page with its footer.

use super::model::{Made, Proof, Report, ReportKennzahl, ReportRow};
use crate::platform::pdf::metrics::{fit, width, wrap};
use crate::platform::pdf::write::{A4_HEIGHT, Fill, Font, Run, Sheet, Stroke};
use crate::taxyears::YearState;

const LEFT: f32 = 50.0;
const RIGHT: f32 = 545.0;
const TOP: f32 = A4_HEIGHT - 56.0;
const BOTTOM: f32 = 70.0;
const FOOTER: f32 = 36.0;
const LIGHT: f32 = 0.85;
const SHADE: f32 = 0.93;

/// Most open points the cover lists before it counts the rest.
const OPEN_SHOWN: usize = 8;

/// The columns of the detail table: where each starts, and the right edges of the two amounts.
const DATE_X: f32 = LEFT;
const TITLE_X: f32 = LEFT + 56.0;
const DETAIL_X: f32 = LEFT + 230.0;
const AMOUNT_RIGHT: f32 = RIGHT - 46.0;
const RECEIPT_RIGHT: f32 = RIGHT;

/// Fills pages top to bottom.
struct Pages {
    sheets: Vec<Sheet>,
    y: f32,
}

impl Pages {
    fn new() -> Pages {
        Pages {
            sheets: vec![Sheet::default()],
            y: TOP,
        }
    }

    fn sheet(&mut self) -> &mut Sheet {
        self.sheets.last_mut().expect("there is always a page")
    }

    fn new_page(&mut self) {
        self.sheets.push(Sheet::default());
        self.y = TOP;
    }

    /// Moves down by `gap`; false when that leaves the page.
    fn down(&mut self, gap: f32) -> bool {
        self.y -= gap;
        self.y >= BOTTOM
    }

    fn text(&mut self, x: f32, size: f32, font: Font, text: &str) {
        let y = self.y;
        self.sheet().runs.push(Run {
            x,
            y,
            size,
            font,
            text: text.to_string(),
        });
    }

    fn center(&mut self, size: f32, font: Font, text: &str) {
        let x = (LEFT + RIGHT - width(font, size, text)) / 2.0;
        self.text(x, size, font, text);
    }

    fn right(&mut self, right: f32, size: f32, font: Font, text: &str) {
        self.text(right - width(font, size, text), size, font, text);
    }

    /// A line across the page `below` points under the baseline.
    fn rule(&mut self, below: f32, gray: f32, thickness: f32) {
        let y = self.y - below;
        self.sheet().strokes.push(Stroke {
            from: (LEFT, y),
            to: (RIGHT, y),
            width: thickness,
            gray,
        });
    }

    /// A shaded band behind the current line, `height` points tall.
    fn band(&mut self, height: f32) {
        let y = self.y - height * 0.32;
        self.sheet().fills.push(Fill {
            x: LEFT - 4.0,
            y,
            width: RIGHT - LEFT + 8.0,
            height,
            gray: SHADE,
        });
    }
}

/// One document in the bundle's appendix and the bundle page it starts on.
#[derive(Clone, Debug, PartialEq)]
pub struct AppendixEntry {
    pub label: String,
    /// Printed under the label.
    pub note: Option<String>,
    pub first_page: usize,
}

/// Lines of the appendix index per page; an entry takes one plus its note's.
pub const APPENDIX_ROWS: usize = 40;

/// Most lines of a note the bundle prints, in the index and in a document's label.
pub const NOTE_LINES: usize = 6;
const NOTE_SIZE: f32 = 8.0;
const NOTE_INDENT: f32 = 12.0;

/// The report's pages; with `appendix`, an index of the documents that follow it ends the report.
pub fn pages(
    report: &Report,
    identity: Option<&str>,
    appendix: Option<&[AppendixEntry]>,
) -> Vec<Sheet> {
    let mut p = Pages::new();
    cover(&mut p, report, identity);
    if report.kennzahlen.iter().any(|k| !k.rows.is_empty()) {
        p.new_page();
        details(&mut p, report);
    }
    if let Some(entries) = appendix {
        appendix_index(&mut p, entries);
    }
    footers(&mut p.sheets, report);
    p.sheets
}

fn appendix_header(p: &mut Pages, first: bool) {
    p.new_page();
    let title = if first {
        "Anhang"
    } else {
        "Anhang (Fortsetzung)"
    };
    p.text(LEFT, 14.0, Font::HelveticaBold, title);
    p.down(24.0);
    p.text(LEFT, 8.0, Font::HelveticaBold, "Dokument");
    p.right(RIGHT, 8.0, Font::HelveticaBold, "ab Seite");
    p.rule(4.0, 0.0, 0.6);
}

fn appendix_index(p: &mut Pages, entries: &[AppendixEntry]) {
    let label_width = RIGHT - LEFT - 70.0;
    let mut used = None;
    for entry in entries {
        let note = entry.note.as_deref().map_or_else(Vec::new, |note| {
            wrap(
                Font::Helvetica,
                NOTE_SIZE,
                note,
                label_width - NOTE_INDENT,
                NOTE_LINES,
            )
        });
        let lines = 1 + note.len();
        match used {
            Some(n) if n + lines <= APPENDIX_ROWS => used = Some(n + lines),
            _ => {
                appendix_header(p, used.is_none());
                used = Some(lines);
            }
        }
        p.down(15.0);
        p.text(
            LEFT,
            9.0,
            Font::Helvetica,
            &fit(Font::Helvetica, 9.0, &entry.label, label_width),
        );
        p.right(RIGHT, 9.0, Font::Helvetica, &entry.first_page.to_string());
        for line in &note {
            p.down(11.0);
            p.text(LEFT + NOTE_INDENT, NOTE_SIZE, Font::Helvetica, line);
        }
        p.rule(4.0, LIGHT, 0.4);
    }
}

fn preliminary(report: &Report) -> bool {
    matches!(report.made, Made::Exported(_)) && report.state == YearState::Open
}

fn day(date: chrono::NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// The year's headline: the return the Werbungskosten belong to.
fn headline(report: &Report) -> String {
    format!("Arbeitnehmerveranlagung {}", report.year)
}

fn cover(p: &mut Pages, report: &Report, identity: Option<&str>) {
    let made = match report.made {
        Made::Closing(date) => format!("Abgeschlossen am {}", day(date)),
        Made::Exported(date) => format!("Exportiert am {}", day(date)),
    };
    p.right(RIGHT, 8.0, Font::Helvetica, &made);
    p.down(11.0);
    p.right(
        RIGHT,
        8.0,
        Font::Helvetica,
        &format!("Regelwerk {}", report.ruleset),
    );
    p.down(30.0);
    p.center(22.0, Font::HelveticaBold, &headline(report));
    p.down(20.0);
    p.center(11.0, Font::Helvetica, "Werbungskosten · Formular L1");
    if let Some(identity) = identity {
        let mut parts = identity.split(" · ");
        if let Some(name) = parts.next() {
            p.down(28.0);
            p.center(12.0, Font::HelveticaBold, name);
        }
        for rest in parts {
            p.down(15.0);
            p.center(10.0, Font::Helvetica, rest);
        }
    }
    if report.state == YearState::Closed && matches!(report.made, Made::Exported(_)) {
        p.down(18.0);
        p.center(9.0, Font::Helvetica, "Steuerjahr abgeschlossen");
    }
    if preliminary(report) {
        p.down(30.0);
        p.band(22.0);
        p.center(
            10.0,
            Font::HelveticaBold,
            &format!(
                "VORLÄUFIG – Steuerjahr {} ist noch offen, die Werte können sich noch ändern.",
                report.year
            ),
        );
    }
    p.down(40.0);
    p.text(
        LEFT,
        11.0,
        Font::HelveticaBold,
        "Kennzahlen für FinanzOnline",
    );
    p.down(20.0);
    kennzahl_table(p, report);
    if !report.answers.is_empty() {
        p.down(30.0);
        p.text(LEFT, 11.0, Font::HelveticaBold, "Angaben");
        for (label, value) in &report.answers {
            p.down(15.0);
            p.text(LEFT, 9.0, Font::Helvetica, label);
            p.right(RIGHT, 9.0, Font::Helvetica, value);
        }
    }
    let hints: Vec<&ReportKennzahl> = report
        .kennzahlen
        .iter()
        .filter(|k| k.hint.is_some() && k.copy != "0,00")
        .collect();
    if !hints.is_empty() {
        p.down(30.0);
        p.text(LEFT, 11.0, Font::HelveticaBold, "Hinweise");
        for k in hints {
            p.down(15.0);
            let hint = k.hint.as_deref().unwrap_or_default();
            let line = format!("KZ {}: {hint}", k.kz);
            p.text(
                LEFT,
                8.5,
                Font::Helvetica,
                &fit(Font::Helvetica, 8.5, &line, RIGHT - LEFT),
            );
        }
    }
    if !report.open.is_empty() {
        p.down(30.0);
        p.text(LEFT, 11.0, Font::HelveticaBold, "Noch offen");
        for point in report.open.iter().take(OPEN_SHOWN) {
            p.down(14.0);
            p.text(
                LEFT,
                8.5,
                Font::Helvetica,
                &fit(Font::Helvetica, 8.5, &format!("• {point}"), RIGHT - LEFT),
            );
        }
        let more = report.open.len().saturating_sub(OPEN_SHOWN);
        if more > 0 {
            p.down(14.0);
            p.text(LEFT, 8.5, Font::Helvetica, &format!("… und {more} weitere"));
        }
    }
    p.down(30.0);
    p.text(
        LEFT,
        8.5,
        Font::Helvetica,
        "Enthält nur Werbungskosten. Andere Einkünfte, Sonderausgaben und außergewöhnliche Belastungen sind nicht enthalten.",
    );
}

fn kennzahl_table(p: &mut Pages, report: &Report) {
    p.band(18.0);
    p.text(LEFT, 9.0, Font::HelveticaBold, "KZ");
    p.text(LEFT + 40.0, 9.0, Font::HelveticaBold, "Bezeichnung");
    p.right(RIGHT, 9.0, Font::HelveticaBold, "Betrag in EUR");
    for k in &report.kennzahlen {
        p.down(17.0);
        p.text(LEFT, 9.5, Font::Helvetica, &k.kz);
        let name = if k.reported {
            format!("{} (von anderen gemeldet, nicht eintragen)", k.name)
        } else {
            k.name.clone()
        };
        p.text(
            LEFT + 40.0,
            9.5,
            Font::Helvetica,
            &fit(Font::Helvetica, 9.5, &name, RIGHT - LEFT - 120.0),
        );
        p.right(RIGHT, 9.5, Font::Helvetica, &k.copy);
        p.rule(5.0, LIGHT, 0.5);
    }
    p.down(20.0);
    p.rule(-13.0, 0.0, 1.0);
    p.text(LEFT, 10.5, Font::HelveticaBold, "Summe Werbungskosten");
    p.right(RIGHT, 10.5, Font::HelveticaBold, &report.total);
}

fn column_heads(p: &mut Pages) {
    p.text(DATE_X, 8.0, Font::HelveticaBold, "Datum");
    p.text(TITLE_X, 8.0, Font::HelveticaBold, "Beschreibung");
    p.text(DETAIL_X, 8.0, Font::HelveticaBold, "Details");
    p.right(AMOUNT_RIGHT, 8.0, Font::HelveticaBold, "Betrag");
    p.right(RECEIPT_RIGHT, 8.0, Font::HelveticaBold, "Beleg");
    p.rule(4.0, 0.0, 0.6);
}

fn group_head(p: &mut Pages, k: &ReportKennzahl, continued: bool) {
    p.band(16.0);
    let suffix = if continued { " (Fortsetzung)" } else { "" };
    p.text(
        LEFT,
        9.5,
        Font::HelveticaBold,
        &format!("KZ {} · {}{suffix}", k.kz, k.name),
    );
    p.right(AMOUNT_RIGHT, 9.5, Font::HelveticaBold, &k.copy);
}

/// A new page that starts with the column heads.
fn continue_on_new_page(p: &mut Pages) {
    p.new_page();
    column_heads(p);
    p.down(18.0);
}

fn details(p: &mut Pages, report: &Report) {
    p.text(LEFT, 14.0, Font::HelveticaBold, "Einzelaufstellung");
    p.down(24.0);
    column_heads(p);
    p.down(10.0);
    for k in report.kennzahlen.iter().filter(|k| !k.rows.is_empty()) {
        // A group starts only where its head and first row fit.
        if !p.down(22.0) || p.y - 14.0 < BOTTOM {
            continue_on_new_page(p);
        }
        group_head(p, k, false);
        for row in &k.rows {
            if !p.down(14.0) {
                continue_on_new_page(p);
                group_head(p, k, true);
                p.down(14.0);
            }
            detail_row(p, row);
        }
        p.down(4.0);
    }
}

fn detail_row(p: &mut Pages, row: &ReportRow) {
    let title = if row.draft {
        format!("{} (Entwurf)", row.title)
    } else {
        row.title.clone()
    };
    p.text(DATE_X, 8.5, Font::Helvetica, &row.date);
    p.text(
        TITLE_X,
        8.5,
        Font::Helvetica,
        &fit(Font::Helvetica, 8.5, &title, DETAIL_X - TITLE_X - 8.0),
    );
    p.text(
        DETAIL_X,
        8.5,
        Font::Helvetica,
        &fit(
            Font::Helvetica,
            8.5,
            &row.detail,
            AMOUNT_RIGHT - DETAIL_X - 36.0,
        ),
    );
    p.right(AMOUNT_RIGHT, 8.5, Font::Helvetica, &row.amount);
    let proof = match row.proof {
        Proof::Receipt(n) => format!("B{n}"),
        Proof::Missing => "fehlt".to_string(),
        Proof::NotNeeded => "–".to_string(),
    };
    p.right(RECEIPT_RIGHT, 8.5, Font::Helvetica, &proof);
    p.rule(4.0, LIGHT, 0.4);
}

fn footers(sheets: &mut [Sheet], report: &Report) {
    let count = sheets.len();
    let left = if preliminary(report) {
        format!("{} · Werbungskosten · VORLÄUFIG", headline(report))
    } else {
        format!("{} · Werbungskosten", headline(report))
    };
    for (i, sheet) in sheets.iter_mut().enumerate() {
        let right = format!("Seite {} von {count}", i + 1);
        sheet.runs.push(Run {
            x: LEFT,
            y: FOOTER,
            size: 7.5,
            font: Font::Helvetica,
            text: left.clone(),
        });
        sheet.runs.push(Run {
            x: RIGHT - width(Font::Helvetica, 7.5, &right),
            y: FOOTER,
            size: 7.5,
            font: Font::Helvetica,
            text: right,
        });
        sheet.strokes.push(Stroke {
            from: (LEFT, FOOTER + 11.0),
            to: (RIGHT, FOOTER + 11.0),
            width: 0.4,
            gray: LIGHT,
        });
    }
}

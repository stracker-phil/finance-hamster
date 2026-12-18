//! The report on A4 pages: a cover page with the value to enter per Kennzahl, then the rows behind them as a
//! table grouped by Kennzahl, each page with its footer.

use super::Numbering;
use super::details::{self, Appendix};
use super::model::{Made, Report};
use super::notes_pdf;
use crate::platform::pdf::metrics::{fit, width};
use crate::platform::pdf::write::{A4_HEIGHT, A4_WIDTH, Fill, Font, Run, Sheet, Stroke};
use crate::platform::pdf::{MARK_MARGIN, page_mark};
use crate::settings::ReportOwner;
use crate::taxyears::YearState;

pub(super) const LEFT: f32 = 50.0;
pub(super) const RIGHT: f32 = 545.0;
pub(super) const TOP: f32 = A4_HEIGHT - 56.0;
pub(super) const BOTTOM: f32 = 70.0;
/// AppKit draws an appended document's mark from the bottom of its line, this far below the baseline.
const MARK_DESCENT: f32 = 2.0;
/// The footer sits where an appended document's mark does, so the page number stays put while paging.
const FOOTER: f32 = MARK_MARGIN as f32 + MARK_DESCENT;
const FOOTER_LEFT: f32 = MARK_MARGIN as f32;
const FOOTER_RIGHT: f32 = A4_WIDTH - MARK_MARGIN as f32;
const FOOTER_SIZE: f32 = 7.5;
const SEPARATOR: &str = " · ";
/// The cover's status line, just under the content's bottom.
const STATUS: f32 = BOTTOM - 12.0;
pub(super) const LIGHT: f32 = 0.85;
pub(super) const SHADE: f32 = 0.93;

const NOTES_GAP: f32 = 24.0;
/// Room the notes' title takes, with the gap to the notes under it.
const NOTES_TITLE: f32 = 15.0;
const NOTES_TITLE_GAP: f32 = 4.0;
/// The notes' rule, gaps and title, kept together on one page.
const NOTES_HEAD: f32 = 2.0 * NOTES_GAP + NOTES_TITLE + NOTES_TITLE_GAP;
/// Most open points the cover lists before it counts the rest.
const OPEN_SHOWN: usize = 8;

/// Fills pages top to bottom.
pub(super) struct Pages {
    pub(super) sheets: Vec<Sheet>,
    pub(super) y: f32,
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

    pub(super) fn new_page(&mut self) {
        self.sheets.push(Sheet::default());
        self.y = TOP;
    }

    /// Moves down by `gap`; false when that leaves the page.
    pub(super) fn down(&mut self, gap: f32) -> bool {
        self.y -= gap;
        self.y >= BOTTOM
    }

    pub(super) fn text(&mut self, x: f32, size: f32, font: Font, text: &str) {
        let run = self.run(x, size, font, text);
        self.sheet().runs.push(run);
    }

    pub(super) fn muted(&mut self, x: f32, size: f32, font: Font, text: &str) {
        let run = self.run(x, size, font, text);
        self.sheet().muted.push(run);
    }

    pub(super) fn muted_right(&mut self, right: f32, size: f32, font: Font, text: &str) {
        self.muted(right - width(font, size, text), size, font, text);
    }

    fn run(&self, x: f32, size: f32, font: Font, text: &str) -> Run {
        Run {
            x,
            y: self.y,
            size,
            font,
            text: text.to_string(),
        }
    }

    pub(super) fn center(&mut self, size: f32, font: Font, text: &str) {
        let x = (LEFT + RIGHT - width(font, size, text)) / 2.0;
        self.text(x, size, font, text);
    }

    pub(super) fn right(&mut self, right: f32, size: f32, font: Font, text: &str) {
        self.text(right - width(font, size, text), size, font, text);
    }

    /// A line across the page `below` points under the baseline.
    pub(super) fn rule(&mut self, below: f32, gray: f32, thickness: f32) {
        let y = self.y - below;
        self.sheet().strokes.push(Stroke {
            from: (LEFT, y),
            to: (RIGHT, y),
            width: thickness,
            gray,
        });
    }

    /// A shaded band behind the current line, `height` points tall.
    pub(super) fn band(&mut self, height: f32) {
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

/// The report's pages; with `appendix`, the detail table also lists the documents that follow the report and
/// the page each starts on. `notes` flow onto the cover under its answers, a rule and their title (ADR 0103,
/// ADR 0105). The footers count `total` pages, or the report's own without it (ADR 0110).
pub fn pages(
    report: &Report,
    owner: &ReportOwner,
    appendix: Option<&Appendix>,
    notes: Option<&str>,
    total: Option<usize>,
) -> Vec<Sheet> {
    let mut p = Pages::new();
    cover(&mut p, report, owner);
    if let Some(notes) = notes {
        notes_head(&mut p);
        p.y = notes_pdf::flow(&mut p.sheets, p.y, notes, BOTTOM);
    }
    let documents = appendix.is_some_and(|a| !a.documents.is_empty());
    if documents || report.kennzahlen.iter().any(|k| !k.rows.is_empty()) {
        p.new_page();
        details::details(&mut p, report, appendix);
    }
    let numbering = total.map(|total| Numbering { first: 1, total });
    footers(&mut p.sheets, &headline(report), owner, numbering);
    p.sheets
}

/// A black rule and the notes' title under the cover's own content, or the title on a new page when they
/// don't fit.
fn notes_head(p: &mut Pages) {
    if p.y - NOTES_HEAD < BOTTOM {
        p.new_page();
    } else {
        p.down(NOTES_GAP);
        p.rule(0.0, 0.0, 0.75);
        p.down(NOTES_GAP);
    }
    p.text(LEFT, 11.0, Font::HelveticaBold, "Sonstige Notizen");
    p.down(NOTES_TITLE_GAP);
}

pub(super) fn day(date: chrono::NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// A day in the report's year, where the year goes without saying.
pub(super) fn day_in_year(date: chrono::NaiveDate) -> String {
    date.format("%d.%m.").to_string()
}

/// The year's headline: the return the Werbungskosten belong to.
fn headline(report: &Report) -> String {
    format!("Arbeitnehmerveranlagung {}", report.year)
}

fn cover(p: &mut Pages, report: &Report, owner: &ReportOwner) {
    p.center(22.0, Font::HelveticaBold, &headline(report));
    p.down(20.0);
    p.center(11.0, Font::Helvetica, "Werbungskosten · Formular L1");
    let mut gap = 28.0;
    if !owner.name.is_empty() {
        p.down(gap);
        p.center(12.0, Font::HelveticaBold, &owner.name);
        gap = 15.0;
    }
    if let Some(numbers) = owner.numbers() {
        p.down(gap);
        p.center(10.0, Font::Helvetica, &numbers);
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
    status_line(p, report);
}

/// When and by which rules the report was made, and how final it is, in one line above the cover's footer.
fn status_line(p: &mut Pages, report: &Report) {
    let made = match report.made {
        Made::Closing(date) => format!("Abgeschlossen am {}", day(date)),
        Made::Exported(date) => format!("Exportiert am {}", day(date)),
    };
    let mut parts = vec![made, format!("Regelwerk {}", report.ruleset)];
    if matches!(report.made, Made::Exported(_)) {
        parts.push(match report.state {
            YearState::Closed => "Steuerjahr abgeschlossen".to_string(),
            YearState::Open => "Entwurf".to_string(),
        });
    }
    let text = parts.join(SEPARATOR);
    p.sheet().runs.push(Run {
        x: RIGHT - width(Font::Helvetica, 8.0, &text),
        y: STATUS,
        size: 8.0,
        font: Font::Helvetica,
        text,
    });
}

fn kennzahl_table(p: &mut Pages, report: &Report) {
    p.band(18.0);
    p.text(LEFT, 9.0, Font::HelveticaBold, "KZ");
    p.text(LEFT + 40.0, 9.0, Font::HelveticaBold, "Bezeichnung");
    p.right(RIGHT, 9.0, Font::HelveticaBold, "Betrag in EUR");
    let mut last: Option<(&str, &str)> = None;
    for k in &report.kennzahlen {
        let new_tab = last.is_none_or(|(tab, _)| tab != k.tab);
        if new_tab {
            p.down(22.0);
            p.text(LEFT, 9.5, Font::HelveticaBold, &format!("Reiter {}", k.tab));
        }
        let new_group = new_tab || last.is_some_and(|(_, group)| group != k.group);
        if new_group && !k.group.is_empty() {
            p.down(16.0);
            p.text(
                LEFT,
                8.5,
                Font::HelveticaOblique,
                &fit(Font::HelveticaOblique, 8.5, &k.group, RIGHT - LEFT),
            );
        }
        last = Some((&k.tab, &k.group));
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
    p.text(LEFT, 10.5, Font::HelveticaBold, "Summe Werbungskosten");
    p.right(RIGHT, 10.5, Font::HelveticaBold, &report.total);
}

/// `left` and the page's mark at the foot of each of `sheets`, the values in black and the labels muted; without
/// `numbering` they count only themselves.
pub(super) fn footers(
    sheets: &mut [Sheet],
    left: &str,
    owner: &ReportOwner,
    numbering: Option<Numbering>,
) {
    let fields = owner.footer_fields();
    let Numbering { first, total } = numbering.unwrap_or(Numbering {
        first: 1,
        total: sheets.len(),
    });
    for (i, sheet) in sheets.iter_mut().enumerate() {
        sheet.muted.push(footer_run(FOOTER_LEFT, left));
        let pieces = page_mark(&fields, first + i, total);
        let wide: f32 = pieces
            .iter()
            .map(|(text, _)| width(Font::Helvetica, FOOTER_SIZE, text))
            .sum();
        let mut x = FOOTER_RIGHT - wide;
        for (text, muted) in pieces {
            let next = x + width(Font::Helvetica, FOOTER_SIZE, &text);
            let run = footer_run(x, &text);
            if muted {
                sheet.muted.push(run);
            } else {
                sheet.runs.push(run);
            }
            x = next;
        }
    }
}

fn footer_run(x: f32, text: &str) -> Run {
    Run {
        x,
        y: FOOTER,
        size: FOOTER_SIZE,
        font: Font::Helvetica,
        text: text.to_string(),
    }
}

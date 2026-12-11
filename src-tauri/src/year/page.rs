//! The tax year page: the total to enter, the year's questions, what needs attention, one copy value per
//! Kennzahl with its rows and note, and the same rows by month.

use chrono::NaiveDate;
use serde::Serialize;
use ts_rs::TS;

use super::estimate::{self, RefundEstimate};
use super::facts::{self, Placed, eur};
use super::form::{self, FilingTab};
use super::{answers, drift, hidden, summary};
use crate::date::DateOrder;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::money::parse_cents;
use crate::payslips;
use crate::settings::NumberFormat;
use crate::taxrules::model::Ruleset;
use crate::taxrules::model::items::{Counts, Item};
use crate::taxyears::{self, YearState};

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct QuestionView {
    pub id: String,
    pub label: String,
    pub help: Option<String>,
    pub unit: Option<String>,
    /// The answer as the field shows it; empty while unanswered.
    pub value: String,
    /// What the empty field shows: what the payslips give so far; empty where nothing does.
    pub placeholder: String,
    pub answered: bool,
    /// Where the value or the placeholder comes from (`Payslips so far: 80 through March; April missing`). The
    /// field stays editable, since a typed answer wins over the months (ADR 0063), unless `read_only`.
    pub source: Option<String>,
    /// The annual payslip (L16) gives the answer, which is changed there (ADR 0066).
    pub read_only: bool,
    /// A count: whole numbers only, 0 to 366.
    pub whole_number: bool,
}

#[derive(Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum AttentionKind {
    /// An ANV payment on an item that needs a document, without one.
    MissingInvoice,
    Draft,
    /// A document without a payment date.
    Undated,
    /// A closed year whose data now gives another value than the one filed.
    ChangedSinceClosing,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct AttentionView {
    pub kind: AttentionKind,
    pub title: String,
    pub detail: String,
    /// The document to open; None for a missing invoice.
    pub document_id: Option<String>,
    /// The amount that waits for its evidence PDF.
    pub entry_id: Option<String>,
    /// The bank line that waits for its invoice.
    pub line_id: Option<String>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum RowKind {
    Document,
    /// An ANV bank line on an item that needs no document.
    Line,
    Amount,
    Trip,
}

/// What "+ Add" offers for a Kennzahl in an open year.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum AddKind {
    Document,
    Amount,
    Trip,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct YearRow {
    pub id: String,
    pub kind: RowKind,
    pub title: String,
    /// `10 Nov · €22.48 · 60 % for work`.
    pub detail: String,
    /// What it counts, `€13.49`.
    pub amount: String,
    pub draft: bool,
    /// The purchase year of a depreciation slice counted in a later year.
    pub carried_from: Option<i32>,
    pub kz: String,
    /// An amount without its evidence PDF.
    pub attach: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct KennzahlView {
    pub key: String,
    pub kz: String,
    /// The legal name, as FinanzOnline shows it.
    pub name: String,
    /// The plain name shown while recording.
    pub label: String,
    /// What belongs here, as examples.
    pub examples: Option<String>,
    /// The plain number to copy into FinanzOnline, `1228,40`.
    pub copy: String,
    /// The same value as money, `€1,228.40`.
    pub total: String,
    pub rows: Vec<YearRow>,
    pub note: Option<String>,
    /// The item's own note from the rules, shown when filing.
    pub hint: Option<String>,
    /// None for an item others report, which never counts.
    pub add: Option<AddKind>,
    /// A trips item's rate, `× €0.50 / km`.
    pub rate: Option<String>,
    /// The label of the page the item opens (`year_open_link`), such as the BMF Pendlerrechner.
    pub link: Option<String>,
    /// Reported by others: shown for reference, never counted.
    pub reported: bool,
    /// Waits behind "Show" in the Categories view: the owner hid it (ADR 0053) and it has no rows.
    pub hidden: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct MonthView {
    /// `November`, `Every month`, `Whole year`.
    pub label: String,
    pub total: String,
    pub rows: Vec<YearRow>,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct YearPage {
    pub year: i32,
    pub ruleset: String,
    pub state: YearState,
    /// `€1,228.40`.
    pub total: String,
    /// `Draft · 2 invoices and 1 answer missing`, `Ready to close`.
    pub progress: String,
    /// Done facts out of all, 0–100.
    pub progress_percent: u32,
    /// Shown when the total is below the Werbungskostenpauschale.
    pub pauschale_note: Option<String>,
    /// None while the year has no income tax tariff (ADR 0065).
    pub refund_estimate: Option<RefundEstimate>,
    pub questions: Vec<QuestionView>,
    pub attention: Vec<AttentionView>,
    pub kennzahlen: Vec<KennzahlView>,
    /// The Kennzahlen with a value to enter, by the L1 form's tabs and headings (ADR 0114, ADR 0115).
    pub filing: Vec<FilingTab>,
    /// The keys of `filing` in the form's order.
    pub filing_order: Vec<String>,
    pub months: Vec<MonthView>,
    /// The date a new amount or trip starts with: today while it is this year, else the year's last day.
    pub entry_date: String,
    pub archived: u32,
}

/// `query` filters the rows by title, Kennzahl or item name.
pub fn page(
    db: &Db,
    year: i32,
    query: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<YearPage> {
    let row = db.read(|c| taxyears::row(c, year))?.ok_or_else(|| {
        AppError::NotFound(crate::tr!("No tax year {year}", "Kein Steuerjahr {year}"))
    })?;
    let ruleset: Ruleset = serde_json::from_str(&row.rules)?;
    let mut given = answers::answers(db, year)?;
    let typed_home_office = given.contains_key(payslips::TELEWORK_QUESTION);
    let home_office = db.read(|c| payslips::home_office(c, year))?;
    // The L16 answers over everything (ADR 0066); without it, the twelve months answer unless typed (ADR 0063).
    if let Some(office) = home_office
        .as_ref()
        .filter(|o| o.annual || (o.complete() && !typed_home_office))
    {
        given.insert(payslips::TELEWORK_QUESTION.to_string(), office.days);
    }
    let asks_home_office = crate::settings::asks_home_office(db.dir());
    if !asks_home_office {
        given
            .entry(payslips::TELEWORK_QUESTION.to_string())
            .or_insert(0);
    }
    let facts = facts::gather(db, year, &ruleset, format, order)?;
    let filter = crate::filter::Filter::new(query);
    let shown = |p: &Placed, item: &Item| {
        filter.keeps([
            p.row.title.as_str(),
            item.kz.as_str(),
            item.name.as_str(),
            item.display_name(),
        ])
    };
    // A tax credit lowers the tax, not the income, so it isn't part of the Werbungskosten total.
    let total: i64 = facts
        .placed
        .iter()
        .filter(|p| ruleset.counts_of(&p.item) != Counts::TaxCredit)
        .map(|p| p.cents)
        .sum();
    let in_view: Vec<&Placed> = facts
        .placed
        .iter()
        .filter(|p| ruleset.items.iter().any(|i| i.key == p.item && shown(p, i)))
        .collect();
    let mut questions = summary::question_views(&ruleset, &given, format);
    if let Some(office) = &home_office {
        for q in questions
            .iter_mut()
            .filter(|q| q.id == payslips::TELEWORK_QUESTION)
        {
            summary::home_office_source(q, office, typed_home_office);
        }
    }
    if !asks_home_office {
        questions.retain(|q| q.id != payslips::TELEWORK_QUESTION);
    }
    let unanswered = questions.iter().filter(|q| !q.answered).count();
    let today = chrono::Local::now().date_naive();
    let over = year < chrono::Datelike::year(&today);
    let (progress, progress_percent) =
        summary::progress_text(&facts, unanswered, questions.len(), over);
    let mut kennzahlen = summary::kennzahlen(
        year,
        &ruleset,
        &facts,
        &given,
        !filter.is_empty(),
        &shown,
        format,
    );
    let hidden = db.read(|c| hidden::hidden(c, year, &ruleset))?;
    for k in &mut kennzahlen {
        k.hidden = hidden.contains(&k.key) && k.rows.is_empty();
    }
    let mut attention = facts.attention;
    if row.state == YearState::Closed && filter.is_empty() {
        attention.extend(drift::restore_filed(db, year, &mut kennzahlen)?);
    }
    let filed: Vec<(&str, &str)> = kennzahlen
        .iter()
        .filter(|k| to_file(k))
        .map(|k| (k.key.as_str(), k.kz.as_str()))
        .collect();
    let filing = form::place(&filed);
    Ok(YearPage {
        year,
        ruleset: row.ruleset.clone(),
        state: row.state,
        total: eur(total, format),
        progress: if row.state == YearState::Closed {
            crate::tr!("Closed", "Abgeschlossen")
        } else {
            progress
        },
        progress_percent,
        pauschale_note: summary::pauschale_note(&ruleset, total, format),
        refund_estimate: estimate::refund(db, year, &ruleset, &facts.placed, format)?,
        kennzahlen,
        filing_order: form::order(&filing),
        filing,
        months: summary::months(&in_view, &facts.payments, format),
        entry_date: entry_date(year, today),
        questions,
        archived: facts.archived as u32,
        attention,
    })
}

/// A field left at 0,00 stays empty in FinanzOnline, so it isn't listed for filing (ADR 0115).
fn to_file(k: &KennzahlView) -> bool {
    parse_cents(&k.copy).is_some_and(|cents| cents != 0)
}

/// Today while it is in `year`, else the year's last day.
fn entry_date(year: i32, today: NaiveDate) -> String {
    if chrono::Datelike::year(&today) == year {
        crate::date::iso(today)
    } else {
        format!("{year}-12-31")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_entry_starts_today_while_the_year_is_the_current_one() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 9).unwrap();

        assert_eq!(entry_date(2026, today), "2026-03-09");
    }

    #[test]
    fn a_new_entry_starts_on_december_31_in_any_other_year() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 9).unwrap();

        for year in [2025, 2027] {
            assert_eq!(entry_date(year, today), format!("{year}-12-31"), "{year}");
        }
    }
}

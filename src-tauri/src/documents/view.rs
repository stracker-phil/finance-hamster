//! The Document page's view: one document with its linked lines, computed amounts and what is still missing.

use serde::Serialize;
use ts_rs::TS;

use super::amounts::{self, Estimate};
use super::depreciation::{self, Schedule};
use super::guess::Guess;
use super::payments::{self, LineChoice};
use super::store::{self, DocState, DocumentRow, VendorRow};
use super::title_of;
use crate::date::DateOrder;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::money::{Money, format_money, format_plain};
use crate::rules::{self, ItemOption};
use crate::settings::NumberFormat;
use crate::statements::store::{self as statements, TransactionRow};
use crate::{tr, tr_plural};

/// A vendor the combo box suggests.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct VendorOption {
    pub name: String,
    /// `2 documents`.
    pub detail: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct DocumentView {
    pub id: String,
    pub title: String,
    pub state: DocState,
    /// Relative to the data folder.
    pub file: String,
    /// `YYYY-MM-DD`, for the date field.
    pub pay_date: Option<String>,
    pub year: Option<i32>,
    pub lines: Vec<LineChoice>,
    /// `€121.23`.
    pub paid: Option<String>,
    /// The amount comes from the linked lines and can't be typed.
    pub paid_from_lines: bool,
    /// The typed amount as the field shows it.
    pub paid_text: Option<String>,
    /// What the empty Paid field shows: the invoice amount when it is in euros, else zero.
    pub paid_placeholder: String,
    pub vendor: Option<String>,
    pub vendors: Vec<VendorOption>,
    /// The items of the payment year, else of the invoice date's year, else of this year.
    pub items: Vec<ItemOption>,
    pub item_key: Option<String>,
    pub work_share: i64,
    /// Present once the amount paid is known.
    pub estimate: Option<Estimate>,
    pub note: String,
    pub invoice_amount: Option<String>,
    pub invoice_currency: String,
    /// The facts still missing before it can be finished, e.g. `payment date`.
    pub missing: Vec<String>,
    /// `3 Apr 2026`, while finished.
    pub finished_on: Option<String>,
    /// `2 Nov 2026`, while excluded.
    pub excluded_on: Option<String>,
    pub exclude_reason: Option<String>,
    /// The schedule of a purchase above the GWG limit.
    pub depreciation: Option<DepreciationView>,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SliceView {
    pub year: i32,
    pub amount: String,
    /// `half year`, `frozen`.
    pub note: Option<String>,
    /// The slice's year is closed, so it can no longer change.
    pub frozen: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct DepreciationView {
    /// What is spread: the counted amount, `€1,500.00`.
    pub cost: String,
    pub years: u32,
    /// The years the rules give, shown beside the choice: `The rules give computers 3 years`.
    pub rule: String,
    /// Changed from the rule's years for this document.
    pub own: bool,
    /// Why it is spread, in words.
    pub why: String,
    pub slices: Vec<SliceView>,
}

fn year_of(date: &str) -> Option<i32> {
    date.get(..4)?.parse().ok()
}

/// The year whose rules offer the items: the payment date's, else the invoice date's, else this year's.
pub fn rules_year(doc: &DocumentRow) -> i32 {
    doc.pay_date
        .as_deref()
        .or(doc.invoice_date.as_deref())
        .and_then(year_of)
        .unwrap_or_else(|| chrono::Datelike::year(&chrono::Local::now()))
}

fn load_document(db: &Db, id: &str) -> AppResult<DocumentRow> {
    db.read(|c| store::document_by_id(c, id))?
        .ok_or_else(|| AppError::NotFound(tr!("No document {id}", "Kein Beleg {id}")))
}

fn vendor_name(doc: &DocumentRow, vendors: &[VendorRow]) -> Option<String> {
    doc.vendor_id
        .as_ref()
        .and_then(|v| vendors.iter().find(|x| &x.id == v))
        .map(|v| v.name.clone())
}

fn line_choices(
    db: &Db,
    lines: &[TransactionRow],
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<LineChoice>> {
    let names = payments::account_names(db)?;
    Ok(lines
        .iter()
        .map(|t| payments::line_choice(t, &names, format, order))
        .collect())
}

/// The document's facts as an invoice's, to look for the bank line that paid it.
fn guess_for(doc: &DocumentRow, vendor: Option<String>) -> Guess {
    Guess {
        vendor,
        amount_cents: doc.invoice_cents.or(doc.paid_cents),
        currency: doc.invoice_currency.clone(),
        invoice_number: doc.invoice_number.clone(),
        invoice_date: doc
            .invoice_date
            .as_deref()
            .or(doc.pay_date.as_deref())
            .and_then(crate::date::parse),
    }
}

fn vendor_options(vendors: &[VendorRow], documents: &[DocumentRow]) -> Vec<VendorOption> {
    vendors
        .iter()
        .map(|v| {
            let count = documents
                .iter()
                .filter(|d| d.vendor_id.as_deref() == Some(v.id.as_str()))
                .count();
            VendorOption {
                name: v.name.clone(),
                detail: tr_plural!(
                    count,
                    "{count} document",
                    "{count} documents",
                    "{count} Beleg",
                    "{count} Belege"
                ),
            }
        })
        .collect()
}

/// What the document paid: the linked lines' net outflow, or the typed amount without lines.
pub fn paid_cents(doc: &DocumentRow, lines: &[TransactionRow]) -> Option<i64> {
    if lines.is_empty() {
        doc.paid_cents
    } else {
        Some(statements::net_outflow(lines))
    }
}

pub fn linked_lines(db: &Db, doc_id: &str) -> AppResult<Vec<TransactionRow>> {
    let mut lines = Vec::new();
    for link in db.read(store::links)? {
        if link.document_id == doc_id
            && let Some(line) =
                db.read(|c| statements::transaction_by_id(c, &link.transaction_id))?
        {
            lines.push(line);
        }
    }
    lines.sort_by(|a, b| a.value_date.cmp(&b.value_date));
    Ok(lines)
}

pub fn document(
    db: &Db,
    id: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<DocumentView> {
    let doc = load_document(db, id)?;
    let vendors = db.read(store::vendors)?;
    let documents = db.read(store::documents)?;
    let lines = linked_lines(db, id)?;
    let year = doc.pay_date.as_deref().and_then(year_of);
    let ruleset = rules::ruleset_for_year(db, rules_year(&doc))?;
    let paid = paid_cents(&doc, &lines);
    let vendor = vendor_name(&doc, &vendors);
    let missing = super::lifecycle::missing(db, &doc)?;
    let on = |at: Option<i64>| {
        at.and_then(chrono::DateTime::from_timestamp_millis)
            .map(|t| {
                crate::date::day_month_year(t.with_timezone(&chrono::Local).date_naive(), order)
            })
    };
    let mut estimate = paid.map(|p| {
        amounts::estimate(
            ruleset.as_ref(),
            p,
            doc.item_key.as_deref(),
            doc.work_share,
            format,
        )
    });
    let depreciation = depreciation_view(db, &doc, paid, format)?;
    // A depreciated purchase counts only its first slice in the year it was paid.
    if let (Some(estimate), Some(spread)) = (estimate.as_mut(), depreciation.as_ref())
        && let Some(first) = spread.slices.first()
    {
        estimate.formula = tr!(
            "year 1 of {} · {} in total",
            "Jahr 1 von {} · {} insgesamt",
            spread.years,
            spread.cost
        );
        estimate.anv = first.amount.clone();
    }
    Ok(DocumentView {
        title: title_of(&doc, &vendors),
        id: doc.id.clone(),
        state: doc.state,
        file: doc.file.clone(),
        pay_date: doc.pay_date.clone(),
        year,
        lines: line_choices(db, &lines, format, order)?,
        paid: paid.map(|c| format_money(&Money::eur(c), format)),
        paid_from_lines: !lines.is_empty(),
        paid_text: doc.paid_cents.map(|c| format_plain(c, format)),
        paid_placeholder: format_plain(
            doc.invoice_cents
                .filter(|_| doc.invoice_currency.as_deref().is_none_or(|c| c == "EUR"))
                .unwrap_or(0),
            format,
        ),
        vendor,
        vendors: vendor_options(&vendors, &documents),
        items: ruleset
            .as_ref()
            .map(rules::item_options)
            .unwrap_or_default(),
        item_key: doc.item_key.clone(),
        work_share: doc.work_share,
        estimate,
        note: doc.note.clone(),
        invoice_amount: doc.invoice_cents.map(|c| format_plain(c, format)),
        invoice_currency: doc.invoice_currency.clone().unwrap_or_else(|| "EUR".into()),
        missing,
        finished_on: on(doc.finished_at),
        excluded_on: on(doc.excluded_at),
        exclude_reason: doc.exclude_reason.clone(),
        depreciation,
    })
}

/// Lines the bank-line picker offers: matches for the document's facts, or lines containing `query`.
pub fn line_options(
    db: &Db,
    id: &str,
    query: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<LineChoice>> {
    let doc = load_document(db, id)?;
    let lines = if query.trim().is_empty() {
        let vendors = db.read(store::vendors)?;
        payments::candidates(db, &guess_for(&doc, vendor_name(&doc, &vendors)))?
    } else {
        payments::search(db, query)?
    };
    line_choices(db, &lines, format, order)
}

/// Only a draft can be edited; finished and excluded documents say what to do first.
pub fn editable(doc: &DocumentRow) -> AppResult<()> {
    match doc.state {
        DocState::Draft => Ok(()),
        DocState::Finished => Err(AppError::InvalidInput(tr!(
            "This document is finished; unlock it to change it",
            "Dieser Beleg ist fertig; entsperre ihn, um ihn zu ändern"
        ))),
        DocState::Excluded => Err(AppError::InvalidInput(tr!(
            "This document is excluded; restore it to change it",
            "Dieser Beleg ist ausgeschlossen; stelle ihn wieder her, um ihn zu ändern"
        ))),
    }
}

/// The Depreciation block of a document whose counted amount is spread over several years.
fn depreciation_view(
    db: &Db,
    doc: &DocumentRow,
    paid: Option<i64>,
    format: NumberFormat,
) -> AppResult<Option<DepreciationView>> {
    let (Some(paid), Some(day), Some(key)) = (
        paid,
        doc.pay_date.as_deref().and_then(crate::date::parse),
        doc.item_key.as_ref(),
    ) else {
        return Ok(None);
    };
    let year = chrono::Datelike::year(&day);
    let Some(ruleset) = rules::ruleset_for_year(db, year)? else {
        return Ok(None);
    };
    let Some(item) = ruleset.items.iter().find(|i| &i.key == key) else {
        return Ok(None);
    };
    let cost = amounts::anv_cents(paid, doc.work_share);
    let schedule = depreciation::schedule(cost, day, item, &ruleset, doc.useful_life);
    let Schedule::Spread {
        asset_class,
        rule_years,
        years,
        half_year,
        slices,
    } = schedule
    else {
        return Ok(None);
    };
    let eur = |c: i64| format_money(&Money::eur(c), format);
    let closed: Vec<i32> = db
        .read(crate::taxyears::rows)?
        .into_iter()
        .filter(|y| y.state == crate::taxyears::YearState::Closed)
        .map(|y| y.year)
        .collect();
    let (cost_text, limit) = (eur(cost), eur(ruleset.settings.gwg_limit.0));
    let mut why = tr_plural!(
        years,
        "{cost_text} is more than {limit}, so it counts over {years} year",
        "{cost_text} is more than {limit}, so it counts over {years} years",
        "{cost_text} ist mehr als {limit} und zählt daher über {years} Jahr",
        "{cost_text} ist mehr als {limit} und zählt daher über {years} Jahre"
    );
    if half_year {
        let setting = &ruleset.settings.half_year_from;
        let from = crate::date::parse(&format!("{year}-{setting}")).map_or_else(
            || setting.clone(),
            |d| crate::date::day_month(d, DateOrder::system()),
        );
        why.push_str(&tr!(
            "; bought from {from} on, the first and the last year count half",
            "; ab {from} gekauft, zählen das erste und das letzte Jahr halb"
        ));
    }
    why.push('.');
    Ok(Some(DepreciationView {
        cost: eur(cost),
        years,
        rule: {
            let class = crate::taxrules::view::asset_class(&asset_class);
            tr!(
                "The rules give {class} {rule_years} years",
                "Die Regeln geben {class} {rule_years} Jahre"
            )
        },
        own: doc.useful_life.is_some_and(|y| y != rule_years),
        why,
        slices: slices
            .iter()
            .map(|s| SliceView {
                year: s.year,
                amount: eur(s.cents),
                note: if closed.contains(&s.year) {
                    Some(tr!("frozen", "eingefroren"))
                } else if s.half {
                    Some(tr!("half year", "halbes Jahr"))
                } else {
                    None
                },
                frozen: closed.contains(&s.year),
            })
            .collect(),
    }))
}

//! The bank lines that may have paid an invoice, how a line shows as a choice, and the documents a line pays.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::Serialize;
use ts_rs::TS;

use super::add::currency_of;
use super::guess::Guess;
use super::store;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::money::{Money, format_money, format_signed};
use crate::review::{key_of, title_of as transaction_title};
use crate::settings::NumberFormat;
use crate::statements::store::{self as statements, TransactionRow};

/// Days between an invoice and the bank line that paid it, either way.
const LINE_WINDOW_DAYS: i64 = 10;
const SUGGESTED_LINES: usize = 3;

/// A bank line the Add sheet offers as the payment.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LineChoice {
    pub id: String,
    pub title: String,
    /// `Business · Tue, 10 Nov 2026 · USD 129.00`.
    pub detail: String,
    /// `10 Nov 2026`, for the document's list of its payments.
    pub day: String,
    pub amount: String,
}

pub(super) fn days_apart(a: &str, b: NaiveDate) -> Option<i64> {
    date::parse(a).map(|a| (a - b).num_days().abs())
}

/// The bank lines that likely paid the invoice: same amount, or the vendor's token, within the line window.
pub(super) fn candidates(db: &Db, guess: &Guess) -> AppResult<Vec<TransactionRow>> {
    let linked = db.read(super::links::paying_lines)?;
    let token = guess.vendor.as_deref().map(key_of);
    let mut scored: Vec<(i64, TransactionRow)> = db
        .read(statements::all_transactions)?
        .into_iter()
        .filter(|t| t.cents < 0 && !linked.contains(&t.id))
        .filter_map(|t| {
            let distance = guess
                .invoice_date
                .and_then(|d| days_apart(&t.value_date, d));
            if distance.is_some_and(|n| n > LINE_WINDOW_DAYS) {
                return None;
            }
            let currency = currency_of(guess);
            let same_amount = guess.amount_cents.is_some_and(|a| {
                if currency == "EUR" {
                    t.cents.abs() == a
                } else {
                    t.original_cents == Some(a)
                        && t.original_currency.as_deref() == Some(currency.as_str())
                }
            });
            let text = format!("{} {}", t.text, t.extra).to_uppercase();
            let names_vendor = token.as_ref().is_some_and(|k| text.contains(k.as_str()));
            if !same_amount && !(names_vendor && distance.is_some()) {
                return None;
            }
            let score = i64::from(same_amount) * 100 + i64::from(names_vendor) * 50
                - distance.unwrap_or(LINE_WINDOW_DAYS);
            Some((score, t))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.value_date.cmp(&a.1.value_date)));
    Ok(scored
        .into_iter()
        .take(SUGGESTED_LINES)
        .map(|(_, t)| t)
        .collect())
}

pub fn line_choice(
    t: &TransactionRow,
    account_names: &HashMap<String, String>,
    format: NumberFormat,
    order: DateOrder,
) -> LineChoice {
    let mut detail = vec![
        account_names
            .get(&t.account_id)
            .cloned()
            .unwrap_or_default(),
    ];
    if let Some(day) = date::parse(&t.value_date) {
        detail.push(date::weekday_short_year(day, order));
    }
    if let (Some(cents), Some(code)) = (t.original_cents, &t.original_currency) {
        detail.push(format_money(
            &Money {
                cents,
                currency: code.clone(),
            },
            format,
        ));
    }
    LineChoice {
        id: t.id.clone(),
        title: transaction_title(t),
        detail: detail.join(" · "),
        day: date::parse(&t.value_date)
            .map(|d| date::day_month_year(d, order))
            .unwrap_or_default(),
        amount: format_signed(&Money::eur(t.cents), format),
    }
}

/// Lines whose text contains `query`, newest first, refunds included; leaves out lines paying a counting document
/// and, with `year`, lines of other years.
pub(super) fn search(db: &Db, query: &str, year: Option<i32>) -> AppResult<Vec<TransactionRow>> {
    const SHOWN: usize = 20;
    let linked = db.read(super::links::paying_lines)?;
    let filter = crate::filter::Filter::new(query);
    let mut lines: Vec<TransactionRow> = db
        .read(statements::all_transactions)?
        .into_iter()
        .filter(|t| !linked.contains(&t.id) && in_year(t, year))
        .filter(|t| {
            filter.keeps([
                transaction_title(t).as_str(),
                t.text.as_str(),
                t.extra.as_str(),
            ])
        })
        .collect();
    lines.reverse();
    lines.truncate(SHOWN);
    Ok(lines)
}

/// Whether the line falls in `year`; every line does without one.
pub(super) fn in_year(t: &TransactionRow, year: Option<i32>) -> bool {
    year.is_none_or(|y| t.value_date.starts_with(&y.to_string()))
}

/// Account names by id, for line details.
/// The line as the picker shows it; None when no line has the id.
pub fn choice_of(
    db: &Db,
    id: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Option<LineChoice>> {
    let names = account_names(db)?;
    Ok(db
        .read(|c| crate::statements::store::transaction_by_id(c, id))?
        .map(|t| line_choice(&t, &names, format, order)))
}

pub fn account_names(db: &Db) -> AppResult<HashMap<String, String>> {
    Ok(db
        .read(crate::accounts::rows)?
        .into_iter()
        .map(|a| (a.id, a.name))
        .collect())
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LinkedDocument {
    pub id: String,
    /// `Pixelforge Ltd. invoice`.
    pub title: String,
}

/// The documents each line pays, by line id.
pub fn by_line(db: &Db) -> AppResult<HashMap<String, Vec<LinkedDocument>>> {
    let documents = db.read(store::documents)?;
    let vendors = db.read(store::vendors)?;
    let by_id: HashMap<&str, &store::DocumentRow> =
        documents.iter().map(|d| (d.id.as_str(), d)).collect();
    let mut out: HashMap<String, Vec<LinkedDocument>> = HashMap::new();
    for link in db.read(store::links)? {
        if let Some(doc) = by_id.get(link.document_id.as_str()) {
            out.entry(link.transaction_id)
                .or_default()
                .push(LinkedDocument {
                    id: doc.id.clone(),
                    title: super::title_of(doc, &vendors),
                });
        }
    }
    Ok(out)
}

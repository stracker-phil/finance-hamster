//! The Subscriptions page's overview (ADR 0113): what the subscriptions cost per month and year, what their bank
//! lines charged in each of the last twelve months, and the categories to narrow the page to.

use chrono::{Datelike, Months, NaiveDate};
use serde::Serialize;
use ts_rs::TS;

use super::Book;
use super::store::SubscriptionRow;
use super::view::Format;
use crate::date;
use crate::tr;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SubscriptionsOverview {
    pub active: u32,
    pub monthly: String,
    pub yearly: String,
    /// What the last twelve months' bank lines charged, ended subscriptions included.
    pub charged: String,
    /// The last twelve months, oldest first.
    pub months: Vec<MonthBar>,
    /// Every category of an active subscription, by name; empty while none has one.
    pub categories: Vec<CategoryChip>,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct MonthBar {
    /// `Dec`.
    pub label: String,
    pub cents: i64,
    pub amount: String,
    /// This month, still running.
    pub current: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct CategoryChip {
    /// The category as stored; empty for the subscriptions without one.
    pub key: String,
    pub label: String,
    /// What its active subscriptions cost per month: `€312.40`.
    pub monthly: String,
}

/// The overview of the subscriptions `picked` keeps; the category chips always list every active one's.
pub fn overview(
    book: &Book,
    picked: impl Fn(&SubscriptionRow) -> bool,
    today: NaiveDate,
    format: &Format,
) -> SubscriptionsOverview {
    let active = || book.subscriptions.iter().filter(|s| s.ended_on.is_none());
    let monthly_of = |s: &SubscriptionRow| book.running(s).monthly_cents(today).unwrap_or(0);
    let monthly: i64 = active().filter(|s| picked(s)).map(monthly_of).sum();
    let count = active().filter(|s| picked(s)).count();
    let first = today.with_day(1).unwrap_or(today);
    let starts: Vec<NaiveDate> = (0..12)
        .rev()
        .filter_map(|back| first.checked_sub_months(Months::new(back)))
        .collect();
    let months: Vec<MonthBar> = starts
        .iter()
        .map(|start| {
            let cents = charged_in(book, &picked, *start);
            MonthBar {
                label: date::short_month(*start).to_string(),
                cents,
                amount: format.eur(cents),
                current: *start == first,
            }
        })
        .collect();
    let charged = months.iter().map(|m| m.cents).sum();
    let mut keys: Vec<&str> = active().map(|s| s.category.as_str()).collect();
    keys.sort_by_key(|k| (k.is_empty(), k.to_lowercase()));
    keys.dedup();
    let categories = if keys.iter().all(|k| k.is_empty()) {
        Vec::new()
    } else {
        keys.into_iter()
            .map(|key| {
                let cents = active().filter(|s| s.category == key).map(monthly_of).sum();
                CategoryChip {
                    key: key.to_string(),
                    label: if key.is_empty() {
                        tr!("No category", "Ohne Kategorie")
                    } else {
                        key.to_string()
                    },
                    monthly: format.eur(cents),
                }
            })
            .collect()
    };
    SubscriptionsOverview {
        active: u32::try_from(count).unwrap_or(u32::MAX),
        monthly: format.eur(monthly),
        yearly: format.eur(monthly * 12),
        charged: format.eur(charged),
        months,
        categories,
    }
}

/// What the picked subscriptions' bank lines charged in the month starting `start`.
fn charged_in(book: &Book, picked: &impl Fn(&SubscriptionRow) -> bool, start: NaiveDate) -> i64 {
    book.subscriptions
        .iter()
        .filter(|s| picked(s))
        .flat_map(|s| book.running(s).charges)
        .filter_map(|line| date::parse(&line.value_date).map(|day| (day, line.cents)))
        .filter(|(day, _)| day.year() == start.year() && day.month() == start.month())
        .map(|(_, cents)| -cents)
        .sum()
}

//! The Subscriptions page: active ones grouped by next charge, the ended ones apart.

use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use ts_rs::TS;

use super::Book;
use super::overview::{SubscriptionsOverview, overview};
use super::schedule::Running;
use super::store::{Interval, IntervalOption, PlanRow, Reminder, ReminderOption, SubscriptionRow};
use crate::date::{self, DateOrder};
use crate::i18n::Text;
use crate::money::{Money, format_money};
use crate::rules::ItemOption;
use crate::settings::NumberFormat;
use crate::tr;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SubscriptionRowView {
    pub id: String,
    pub name: String,
    pub letter: String,
    pub tone: i64,
    pub anv: bool,
    /// `Monthly · USD 24.00`.
    pub interval: String,
    /// The latest price change while it is recent: `+€2.00 since Oct`.
    pub change: Option<String>,
    /// `Tomorrow`, `9 Dec`.
    pub next: String,
    pub amount: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SubscriptionGroup {
    pub label: String,
    pub total: String,
    pub rows: Vec<SubscriptionRowView>,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct EndedRowView {
    pub id: String,
    pub name: String,
    pub letter: String,
    pub tone: i64,
    pub interval: String,
    /// `Ended 31 Aug 2026 · last charge 3 Aug 2026`.
    pub ended: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SubscriptionsView {
    pub overview: SubscriptionsOverview,
    pub groups: Vec<SubscriptionGroup>,
    pub ended: Vec<EndedRowView>,
    /// No subscription at all, before filtering.
    pub empty: bool,
    /// Every category in use, for the sheet's menu.
    pub categories: Vec<String>,
    /// The items an ANV subscription can count on.
    pub items: Vec<ItemOption>,
    /// The sheets' choices with their labels; Settings → Reminders uses the reminders too.
    pub intervals: Vec<IntervalOption>,
    pub reminders: Vec<ReminderOption>,
    /// How many tile colors the sheet's tile cycles through.
    pub tones: i64,
}

pub struct Format {
    pub number: NumberFormat,
    pub order: DateOrder,
}

impl Format {
    pub fn eur(&self, cents: i64) -> String {
        format_money(&Money::eur(cents), self.number)
    }

    pub fn money(&self, cents: i64, currency: &str) -> String {
        format_money(
            &Money {
                cents,
                currency: currency.into(),
            },
            self.number,
        )
    }

    /// `Tomorrow`, `Today`, `9 Dec`, or `9 Dec 2027` beyond a month or in another year.
    pub fn next(&self, next: NaiveDate, today: NaiveDate) -> String {
        match (next - today).num_days() {
            0 => tr!("Today", "Heute"),
            1 => tr!("Tomorrow", "Morgen"),
            n if n > 31 || next.year() != today.year() => date::day_month_year(next, self.order),
            _ => date::day_month(next, self.order),
        }
    }
}

/// `Monthly`, or `Monthly · USD 24.00` for a plan in another currency.
pub fn interval_text(plan: Option<&PlanRow>, format: &Format) -> String {
    match plan {
        Some(p) if p.currency != "EUR" => {
            format!(
                "{} · {}",
                p.interval.label(),
                format.money(p.cents, &p.currency)
            )
        }
        Some(p) => p.interval.label().into(),
        None => String::new(),
    }
}

/// The latest plan's price change within three months of today: `+€2.00 since Oct`.
fn recent_change(running: &Running, today: NaiveDate, format: &Format) -> Option<String> {
    let [.., before, last] = running.plans.as_slice() else {
        return None;
    };
    let start = date::parse(&last.start)?;
    if before.currency != last.currency || (today - start).num_days() > 92 || start > today {
        return None;
    }
    let difference = last.cents - before.cents;
    if difference == 0 {
        return None;
    }
    let sign = if difference > 0 { "+" } else { "\u{2212}" };
    let amount = format.money(difference.abs(), &last.currency);
    let month = date::short_month(start);
    Some(tr!(
        "{sign}{amount} since {month}",
        "{sign}{amount} seit {month}"
    ))
}

fn row_view(
    running: &Running,
    next: NaiveDate,
    charge: Option<i64>,
    today: NaiveDate,
    format: &Format,
) -> SubscriptionRowView {
    let sub = running.sub;
    SubscriptionRowView {
        id: sub.id.clone(),
        name: sub.name.clone(),
        letter: crate::tile::letter(&sub.name),
        tone: sub.tone,
        anv: sub.item_key.is_some(),
        interval: interval_text(running.current(today), format),
        change: recent_change(running, today, format),
        next: format.next(next, today),
        amount: charge.map_or_else(String::new, |c| format.eur(c)),
    }
}

fn ended_view(running: &Running, today: NaiveDate, format: &Format) -> EndedRowView {
    let sub = running.sub;
    let mut ended = sub
        .ended_on
        .as_deref()
        .and_then(date::parse)
        .map(|d| {
            let day = date::day_month_year(d, format.order);
            tr!("Ended {day}", "Beendet am {day}")
        })
        .unwrap_or_default();
    if let Some(last) = running
        .charges
        .last()
        .and_then(|c| date::parse(&c.value_date))
    {
        let day = date::day_month_year(last, format.order);
        ended.push_str(&tr!(" · last charge {day}", " · letzte Abbuchung {day}"));
    }
    EndedRowView {
        id: sub.id.clone(),
        name: sub.name.clone(),
        letter: crate::tile::letter(&sub.name),
        tone: sub.tone,
        interval: interval_text(running.current(today), format),
        ended,
    }
}

/// A charge overdue was due before today and no bank line shows it yet.
const GROUPS: [(Text, i64, i64); 4] = [
    (Text::new("Overdue", "Überfällig"), i64::MIN, -1),
    (Text::new("Next 7 days", "Nächste 7 Tage"), 0, 7),
    (Text::new("Next 30 days", "Nächste 30 Tage"), 8, 31),
    (Text::new("Later", "Später"), 32, i64::MAX),
];

/// `query` keeps the subscriptions whose name or category contains it; `category` only those in it (empty: the
/// ones without a category), the overview too.
pub fn subscriptions(
    book: &Book,
    items: Vec<ItemOption>,
    query: &str,
    category: Option<&str>,
    today: NaiveDate,
    format: &Format,
) -> SubscriptionsView {
    let filter = crate::filter::Filter::new(query);
    let picked = |s: &SubscriptionRow| category.is_none_or(|c| s.category == c);
    let shown =
        |s: &SubscriptionRow| picked(s) && filter.keeps([s.name.as_str(), s.category.as_str()]);
    let mut active: Vec<(NaiveDate, SubscriptionRowView, i64)> = Vec::new();
    let mut ended = Vec::new();
    for sub in &book.subscriptions {
        let running = book.running(sub);
        if sub.ended_on.is_some() {
            if shown(sub) {
                ended.push(ended_view(&running, today, format));
            }
            continue;
        }
        if let (true, Some(next)) = (shown(sub), running.next_charge(today)) {
            let charge = running.charge_cents(today);
            active.push((
                next,
                row_view(&running, next, charge, today, format),
                charge.unwrap_or(0),
            ));
        }
    }
    active.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.name.cmp(&b.1.name)));
    let groups = GROUPS
        .iter()
        .filter_map(|(label, from, to)| {
            let rows: Vec<_> = active
                .iter()
                .filter(|(next, ..)| (from..=to).contains(&&(*next - today).num_days()))
                .collect();
            (!rows.is_empty()).then(|| SubscriptionGroup {
                label: label.get().into(),
                total: format.eur(rows.iter().map(|(.., c)| c).sum()),
                rows: rows.into_iter().map(|(_, row, _)| row.clone()).collect(),
            })
        })
        .collect();
    let mut categories: Vec<String> = book
        .subscriptions
        .iter()
        .map(|s| s.category.clone())
        .filter(|c| !c.is_empty())
        .collect();
    categories.sort();
    categories.dedup();
    SubscriptionsView {
        overview: overview(book, picked, today, format),
        groups,
        ended,
        empty: book.subscriptions.is_empty(),
        categories,
        items,
        intervals: Interval::options(),
        reminders: Reminder::options(),
        tones: crate::tile::TONES,
    }
}

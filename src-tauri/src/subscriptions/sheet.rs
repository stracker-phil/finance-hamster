//! What the New and Change Plan sheets start from and what the New sheet shows while typing.

use chrono::NaiveDate;
use serde::Serialize;
use ts_rs::TS;

use super::edit::SubscriptionForm;
use super::matcher::Matchers;
use super::store::{Interval, PlanRow, Reminder, SubscriptionRow};
use super::view::Format;
use crate::date;
use crate::error::{AppError, AppResult};
use crate::money::format_plain;
use crate::review::{key_of, title_of};
use crate::statements::store::{self as statements, TransactionRow};
use crate::tr;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct MatchCount {
    /// `Matches 7 charges, the last on 9 Nov`.
    pub text: String,
    pub count: u32,
    /// The tile's letter for the name as typed.
    pub letter: String,
    /// The start date's label: `First charge` before today, else `Next charge`.
    pub start_label: String,
}

/// How many lines a form would match, and what else the sheet shows of it while typing.
pub fn match_count(
    lines: &[TransactionRow],
    form: &SubscriptionForm,
    today: NaiveDate,
    format: &Format,
) -> MatchCount {
    let sub = SubscriptionRow {
        id: "draft".into(),
        name: form.name.clone(),
        tone: 0,
        category: String::new(),
        ended_on: None,
        reminder: Reminder::Off,
        item_key: None,
        match_text: form.match_text.clone(),
        exact_only: form.exact_only,
        notes: String::new(),
        created_at: 0,
    };
    let plan = PlanRow {
        id: "draft".into(),
        subscription_id: "draft".into(),
        name: String::new(),
        cents: crate::money::parse_cents(&form.amount).map_or(0, i64::abs),
        currency: form.currency.trim().to_uppercase(),
        interval: form.interval,
        start: "0000-01-01".into(),
        end: None,
        created_at: 0,
    };
    let looked_for = sub.matched();
    let matchers = Matchers::new(vec![sub], vec![plan]);
    let assignment = matchers.assign(lines, &[], |_| true);
    let matched: Vec<&TransactionRow> = lines
        .iter()
        .filter(|l| assignment.charge_of(&l.id).is_some())
        .collect();
    let count = matched.len() as u32;
    let last = matched
        .iter()
        .filter_map(|l| date::parse(&l.value_date))
        .max();
    let text = match (count, last) {
        _ if !looked_for => tr!(
            "Not looked for in the statements: a reminder only",
            "Wird in den Kontoauszügen nicht gesucht: nur eine Erinnerung"
        ),
        (0, _) | (_, None) => tr!(
            "No charge in the statements matches yet",
            "Noch keine Abbuchung in den Kontoauszügen passt"
        ),
        (1, Some(last)) => {
            let day = date::day_month_year(last, format.order);
            tr!(
                "Matches 1 charge, on {day}",
                "Passt zu 1 Abbuchung, am {day}"
            )
        }
        (n, Some(last)) => {
            let day = date::day_month_year(last, format.order);
            tr!(
                "Matches {n} charges, the last on {day}",
                "Passt zu {n} Abbuchungen, die letzte am {day}"
            )
        }
    };
    MatchCount {
        text,
        count,
        letter: crate::tile::letter(&form.name),
        start_label: start_label(&form.start, today),
    }
}

/// A New Subscription form from a bank line; `term` (text of the line) becomes its match text. The lines of
/// the account with that text give the first charge and, by their gaps, the interval; `reminder` is the
/// default from Settings.
pub fn prefill(
    conn: &rusqlite::Connection,
    line_id: &str,
    term: Option<&str>,
    reminder: Reminder,
    format: &Format,
) -> AppResult<SubscriptionForm> {
    let line = statements::transaction_by_id(conn, line_id)?
        .ok_or_else(|| AppError::NotFound(tr!("No line {line_id}", "Keine Buchung {line_id}")))?;
    let match_text = crate::review::rule_term(&line, term)?;
    let mut dates: Vec<NaiveDate> = statements::all_transactions(conn)?
        .into_iter()
        .filter(|t| {
            t.account_id == line.account_id
                && crate::rules::engine::line_text(t).contains(&match_text)
        })
        .filter_map(|t| date::parse(&t.value_date))
        .collect();
    dates.sort_unstable();
    dates.dedup();
    Ok(SubscriptionForm {
        match_text,
        // The first charge is the oldest matching line, not the one being reviewed.
        start: dates
            .first()
            .map_or_else(|| line.value_date.clone(), |d| date::iso(*d)),
        interval: interval_of(&dates),
        ..prefill_from(&line, reminder, format)
    })
}

/// The interval of charges on `dates` (sorted): the median gap between them; monthly with fewer than two.
pub fn interval_of(dates: &[NaiveDate]) -> Interval {
    let mut gaps: Vec<i64> = dates
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).num_days())
        .collect();
    gaps.sort_unstable();
    gaps.get(gaps.len() / 2)
        .map_or(Interval::Monthly, |gap| Interval::from_gap(*gap))
}

/// The empty New Subscription form: first charge on `start`, `reminder` the default from Settings.
pub fn blank(start: String, reminder: Reminder) -> SubscriptionForm {
    SubscriptionForm {
        name: String::new(),
        tone: 0,
        category: String::new(),
        active: true,
        ended_on: None,
        amount: String::new(),
        currency: "EUR".into(),
        interval: Interval::Monthly,
        start,
        reminder,
        item_key: None,
        match_text: String::new(),
        exact_only: false,
        notes: String::new(),
    }
}

pub fn prefill_from(
    line: &TransactionRow,
    reminder: Reminder,
    format: &Format,
) -> SubscriptionForm {
    let title = title_of(line);
    let (cents, currency) = match (&line.original_currency, line.original_cents) {
        (Some(code), Some(cents)) => (cents.abs(), code.clone()),
        _ => (line.cents.abs(), "EUR".to_string()),
    };
    SubscriptionForm {
        tone: crate::tile::tone(title.len()),
        amount: format_plain(cents, format.number),
        currency,
        match_text: key_of(&title),
        name: title,
        ..blank(line.value_date.clone(), reminder)
    }
}

/// The label of a new subscription's start date: its first charge when in the past, else its next one.
fn start_label(start: &str, today: NaiveDate) -> String {
    if date::parse(start).is_some_and(|day| day < today) {
        tr!("First charge", "Erste Abbuchung")
    } else {
        tr!("Next charge", "Nächste Abbuchung")
    }
}

/// The last day of the current plan when the next starts on `start`: `31 Mar 2026`; None for no date.
pub fn plan_ends(start: &str, format: &Format) -> Option<String> {
    date::parse(start)?
        .pred_opt()
        .map(|day| date::day_month_year(day, format.order))
}

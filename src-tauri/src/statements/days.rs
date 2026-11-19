//! The Accounts page's day grid (ADR 0074): one box per day of a year, by whether the account's statements cover
//! it and whether its lines are all decided.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use super::store::{StatementRow, TRANSACTIONS};
use super::view::ranges;
use crate::accounts::AccountRow;
use crate::date::{self, DateOrder};
use crate::error::AppResult;
use crate::rules::store::DECISIONS;
use crate::{tr, tr_plural};

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum DayState {
    /// Covered by a statement, every line decided; also a covered day without lines.
    Done,
    /// Covered, with lines still waiting in Review.
    Waiting,
    /// No statement covers it, though a newer one exists: a hole in the chain.
    Missing,
    /// After the newest statement, up to today.
    Pending,
    Later,
    /// Before the account was opened or after it was closed; drawn as an empty slot.
    Outside,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct DayCover {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub state: DayState,
    /// 0 for no lines, then 1, 2 to 3, 4 and more: a fixed scale, so a day keeps its shade until its own lines change.
    pub level: u8,
    pub tip: String,
}

/// Each day's line count and how many of them wait for a decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayLines {
    pub total: u32,
    pub waiting: u32,
}

/// The account's lines in `year`, by value date.
pub fn lines_by_day(
    conn: &Connection,
    account_id: &str,
    year: i32,
) -> AppResult<HashMap<NaiveDate, DayLines>> {
    let mut query = conn.prepare(&format!(
        "SELECT t.value_date, COUNT(*), SUM(CASE WHEN d.id IS NULL THEN 1 ELSE 0 END) \
         FROM {TRANSACTIONS} t LEFT JOIN {DECISIONS} d ON d.id = t.id \
         WHERE t.account_id = ? AND substr(t.value_date, 1, 4) = ? GROUP BY t.value_date"
    ))?;
    let rows = query.query_map(rusqlite::params![account_id, year.to_string()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            DayLines {
                total: row.get(1)?,
                waiting: row.get(2)?,
            },
        ))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (day, lines) = row?;
        if let Some(day) = date::parse(&day) {
            out.insert(day, lines);
        }
    }
    Ok(out)
}

/// The first day the account must be covered from: its opening date, else January 1 of its first statement's year.
fn start(account: &AccountRow, statements: &[StatementRow]) -> Option<NaiveDate> {
    account
        .opened_on
        .as_deref()
        .and_then(date::parse)
        .or_else(|| {
            let year = statements.iter().map(|s| s.year).min()?;
            NaiveDate::from_ymd_opt(year, 1, 1)
        })
}

fn level(total: u32) -> u8 {
    match total {
        0 => 0,
        1 => 1,
        2..=3 => 2,
        _ => 3,
    }
}

/// A day a statement covers: waiting while any of its lines is undecided, else done.
fn covered(found: DayLines, heading: &str, label: &str) -> (DayState, String) {
    let total = found.total;
    let count = tr_plural!(
        total,
        "{total} line",
        "{total} lines",
        "{total} Buchung",
        "{total} Buchungen"
    );
    if found.waiting > 0 {
        let waiting = found.waiting;
        let tip = tr!(
            "{heading} · {count}, {waiting} waiting · {label}",
            "{heading} · {count}, {waiting} offen · {label}"
        );
        (DayState::Waiting, tip)
    } else if total == 0 {
        let tip = tr!(
            "{heading} · no lines · {label}",
            "{heading} · keine Buchungen · {label}"
        );
        (DayState::Done, tip)
    } else {
        (DayState::Done, format!("{heading} · {count} · {label}"))
    }
}

/// Every day of `year`, January 1 first.
pub fn days(
    account: &AccountRow,
    statements: &[StatementRow],
    lines: &HashMap<NaiveDate, DayLines>,
    year: i32,
    today: NaiveDate,
    order: DateOrder,
) -> Vec<DayCover> {
    let covers = ranges(statements);
    let newest = covers.iter().map(|(_, to, _)| *to).max();
    let start = start(account, statements);
    let end = account.closed_on.as_deref().and_then(date::parse);
    let Some(first) = NaiveDate::from_ymd_opt(year, 1, 1) else {
        return Vec::new();
    };
    first
        .iter_days()
        .take_while(|day| day.year() == year)
        .map(|day| {
            let found = lines.get(&day).copied().unwrap_or_default();
            let heading = || date::weekday_short_year(day, order);
            let covering = covers
                .iter()
                .find(|(from, to, _)| (*from..=*to).contains(&day));
            let (state, tip) = if start.is_some_and(|s| day < s) || end.is_some_and(|e| day > e) {
                (DayState::Outside, String::new())
            } else if day > today {
                let heading = heading();
                let tip = tr!("{heading} · still ahead", "{heading} · steht noch bevor");
                (DayState::Later, tip)
            } else if let Some((_, _, label)) = covering {
                covered(found, &heading(), label)
            } else if newest.is_some_and(|n| day < n) {
                let heading = heading();
                let tip = tr!(
                    "{heading} · no statement covers this day",
                    "{heading} · kein Kontoauszug deckt diesen Tag ab"
                );
                (DayState::Missing, tip)
            } else {
                let heading = heading();
                let tip = tr!(
                    "{heading} · not imported yet",
                    "{heading} · noch nicht importiert"
                );
                (DayState::Pending, tip)
            };
            DayCover {
                date: date::iso(day),
                state,
                level: level(found.total),
                tip,
            }
        })
        .collect()
}

/// Monday-first weekday of January 1, the empty slots before it in the first week column.
pub fn lead(year: i32) -> u32 {
    NaiveDate::from_ymd_opt(year, 1, 1).map_or(0, |d| d.weekday().num_days_from_monday())
}

pub fn column(day: NaiveDate) -> u32 {
    (lead(day.year()) + day.ordinal0()) / 7
}

/// The week columns `year` spans.
pub fn weeks(year: i32) -> u32 {
    NaiveDate::from_ymd_opt(year, 12, 31).map_or(0, |d| column(d) + 1)
}

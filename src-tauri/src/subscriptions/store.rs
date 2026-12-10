//! The `subscriptions` and `plans` rows.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppResult;
use crate::i18n::Text;

pub const SUBSCRIPTIONS: &str = "subscriptions";
pub const PLANS: &str = "plans";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Interval {
    Monthly,
    EveryTwoMonths,
    Quarterly,
    Yearly,
}

/// One choice of a sheet's interval or reminder control, with its label.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct IntervalOption {
    pub value: Interval,
    pub label: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ReminderOption {
    pub value: Reminder,
    pub label: String,
}

impl Interval {
    pub const ALL: [Interval; 4] = [
        Interval::Monthly,
        Interval::EveryTwoMonths,
        Interval::Quarterly,
        Interval::Yearly,
    ];

    pub fn options() -> Vec<IntervalOption> {
        Self::ALL
            .iter()
            .map(|&value| IntervalOption {
                value,
                label: value.label().into(),
            })
            .collect()
    }

    /// The interval whose length is closest to `days` between charges.
    pub fn from_gap(days: i64) -> Interval {
        match days {
            ..=45 => Interval::Monthly,
            46..=75 => Interval::EveryTwoMonths,
            76..=135 => Interval::Quarterly,
            _ => Interval::Yearly,
        }
    }

    fn parse(text: &str) -> Interval {
        match text {
            "every_two_months" => Interval::EveryTwoMonths,
            "quarterly" => Interval::Quarterly,
            "yearly" => Interval::Yearly,
            _ => Interval::Monthly,
        }
    }

    pub fn months(self) -> u32 {
        match self {
            Interval::Monthly => 1,
            Interval::EveryTwoMonths => 2,
            Interval::Quarterly => 3,
            Interval::Yearly => 12,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Interval::Monthly => Text::new("Monthly", "Monatlich"),
            Interval::EveryTwoMonths => Text::new("Every 2 Months", "Zweimonatlich"),
            Interval::Quarterly => Text::new("Quarterly", "Vierteljährlich"),
            Interval::Yearly => Text::new("Yearly", "Jährlich"),
        }
        .get()
    }
}

/// How long before a charge the reminder comes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Reminder {
    Off,
    OneDay,
    ThreeDays,
    OneWeek,
}

impl Reminder {
    pub const ALL: [Reminder; 4] = [
        Reminder::Off,
        Reminder::OneDay,
        Reminder::ThreeDays,
        Reminder::OneWeek,
    ];

    pub fn options() -> Vec<ReminderOption> {
        Self::ALL
            .iter()
            .map(|&value| ReminderOption {
                value,
                label: value.label().into(),
            })
            .collect()
    }

    fn parse(text: &str) -> Reminder {
        match text {
            "one_day" => Reminder::OneDay,
            "three_days" => Reminder::ThreeDays,
            "one_week" => Reminder::OneWeek,
            _ => Reminder::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Reminder::Off => Text::new("Off", "Aus"),
            Reminder::OneDay => Text::new("1 day before", "1 Tag vorher"),
            Reminder::ThreeDays => Text::new("3 days before", "3 Tage vorher"),
            Reminder::OneWeek => Text::new("1 week before", "1 Woche vorher"),
        }
        .get()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SubscriptionRow {
    pub id: String,
    pub name: String,
    /// The tile's colour, one of the palette's account tones.
    pub tone: i64,
    pub category: String,
    /// `YYYY-MM-DD`, the last day it runs; None while active.
    pub ended_on: Option<String>,
    pub reminder: Reminder,
    /// Each charge counts as an ANV payment on this item.
    pub item_key: Option<String>,
    /// Bank text a charge contains, case-insensitive; empty for one never looked for in the statements.
    pub match_text: String,
    /// Only the plan's exact amount is this subscription; otherwise another amount asks in Review.
    pub exact_only: bool,
    /// Free text, such as where to cancel it or which account pays it.
    pub notes: String,
    pub created_at: i64,
}

impl SubscriptionRow {
    /// Whether its charges are looked for in the statements.
    pub fn matched(&self) -> bool {
        !self.match_text.trim().is_empty()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PlanRow {
    pub id: String,
    pub subscription_id: String,
    pub name: String,
    /// The amount in the plan's own currency, without sign.
    pub cents: i64,
    pub currency: String,
    pub interval: Interval,
    /// `YYYY-MM-DD`; the first day of the plan.
    pub start: String,
    /// The last day of the plan; None for the current one.
    pub end: Option<String>,
    pub created_at: i64,
}

impl PlanRow {
    pub fn covers(&self, day: &str) -> bool {
        self.start.as_str() <= day && self.end.as_deref().is_none_or(|end| day <= end)
    }
}

pub fn subscriptions(conn: &Connection) -> AppResult<Vec<SubscriptionRow>> {
    let mut query = conn.prepare(&format!(
        "SELECT id, name, tone, category, ended_on, reminder, item_key, match_text, exact_only, notes, created_at \
         FROM {SUBSCRIPTIONS} ORDER BY name COLLATE NOCASE, id"
    ))?;
    let rows = query.query_map([], |row| {
        let reminder: String = row.get(5)?;
        Ok(SubscriptionRow {
            id: row.get(0)?,
            name: row.get(1)?,
            tone: row.get(2)?,
            category: row.get(3)?,
            ended_on: row.get(4)?,
            reminder: Reminder::parse(&reminder),
            item_key: row.get(6)?,
            match_text: row.get(7)?,
            exact_only: row.get(8)?,
            notes: row.get(9)?,
            created_at: row.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every plan, oldest start first.
pub fn plans(conn: &Connection) -> AppResult<Vec<PlanRow>> {
    let mut query = conn.prepare(&format!(
        "SELECT id, subscription_id, name, cents, currency, interval, start, end, created_at FROM {PLANS} \
         ORDER BY start, created_at"
    ))?;
    let rows = query.query_map([], |row| {
        let interval: String = row.get(5)?;
        Ok(PlanRow {
            id: row.get(0)?,
            subscription_id: row.get(1)?,
            name: row.get(2)?,
            cents: row.get(3)?,
            currency: row.get(4)?,
            interval: Interval::parse(&interval),
            start: row.get(6)?,
            end: row.get(7)?,
            created_at: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

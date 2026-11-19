//! What narrows the Account page's lines (ADR 0070): which decisions show, then conditions that must all hold. A
//! condition still being typed (no value or an unreadable one) keeps every line.

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::lines::LineStatus;
use super::store::TransactionRow;
use crate::filter::Filter;

/// Which decisions the list shows.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum LineShow {
    #[default]
    All,
    /// Without ignored lines and transfers.
    HideIgnored,
    /// Only lines still waiting for a decision.
    Open,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum AmountOp {
    Equals,
    Above,
    Below,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum DateOp {
    On,
    Before,
    After,
    /// Today and the days before it, as many as the value says.
    LastDays,
    /// A `YYYY-MM` month.
    InMonth,
}

/// One condition; amounts compare without sign, so `above 10` keeps a payment of €12 and a credit of €12.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(tag = "field", rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum LineCondition {
    /// Lines of these accounts; offered on the list of all accounts only.
    Account {
        ids: Vec<String>,
    },
    Description {
        text: String,
    },
    Amount {
        op: AmountOp,
        value: String,
    },
    /// `YYYY-MM-DD`, a day count or `YYYY-MM`, by `op`.
    Date {
        op: DateOp,
        value: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LineFilter {
    pub show: LineShow,
    pub conditions: Vec<LineCondition>,
}

/// The merchant, counterparty and booking text, as the header's filter field searches them.
pub fn texts(t: &TransactionRow) -> impl Iterator<Item = &str> {
    [
        t.merchant.as_deref(),
        t.counterparty.as_deref(),
        Some(t.text.as_str()),
    ]
    .into_iter()
    .flatten()
}

impl LineCondition {
    fn keeps(&self, t: &TransactionRow, today: NaiveDate) -> bool {
        match self {
            Self::Account { ids } => ids.is_empty() || ids.contains(&t.account_id),
            Self::Description { text } => Filter::new(text).keeps(texts(t)),
            Self::Amount { op, value } => crate::money::parse_cents(value).is_none_or(|cents| {
                let amount = t.cents.abs();
                match op {
                    AmountOp::Equals => amount == cents.abs(),
                    AmountOp::Above => amount > cents.abs(),
                    AmountOp::Below => amount < cents.abs(),
                }
            }),
            Self::Date { op, value } => {
                let Some(day) = crate::date::parse(&t.value_date) else {
                    return false;
                };
                match op {
                    DateOp::On => crate::date::parse(value).is_none_or(|d| day == d),
                    DateOp::Before => crate::date::parse(value).is_none_or(|d| day < d),
                    DateOp::After => crate::date::parse(value).is_none_or(|d| day > d),
                    DateOp::LastDays => value
                        .trim()
                        .parse::<u64>()
                        .ok()
                        .filter(|n| *n > 0)
                        .and_then(|n| today.checked_sub_days(Days::new(n - 1)))
                        .is_none_or(|from| day >= from && day <= today),
                    DateOp::InMonth => {
                        value.trim().is_empty() || t.value_date.starts_with(value.trim())
                    }
                }
            }
        }
    }
}

impl LineFilter {
    pub fn keeps(&self, t: &TransactionRow, status: LineStatus, today: NaiveDate) -> bool {
        let shown = match self.show {
            LineShow::All => true,
            LineShow::HideIgnored => !matches!(status, LineStatus::Ignored | LineStatus::Transfer),
            LineShow::Open => status == LineStatus::Review,
        };
        shown && self.conditions.iter().all(|c| c.keeps(t, today))
    }

    /// Whether anything narrows the list, so a statement without kept lines is left out.
    pub fn narrows(&self) -> bool {
        self.show != LineShow::All || !self.conditions.is_empty()
    }
}

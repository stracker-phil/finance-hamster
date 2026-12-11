//! What narrows the Account page's lines (ADR 0070, ADR 0071, ADR 0072): only the open ones or all, then conditions
//! that must all hold; the header's filter text searches the descriptions. A condition still being typed (no value or an
//! unreadable one) keeps every line.

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::line_view::LineStatus;
use super::store::TransactionRow;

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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Direction {
    Incoming,
    Outgoing,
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
    Amount {
        op: AmountOp,
        value: String,
    },
    /// `YYYY-MM-DD`, a day count or `YYYY-MM`, by `op`.
    Date {
        op: DateOp,
        value: String,
    },
    Direction {
        value: Direction,
    },
    /// ANV lines of this item key, also through a subscription that counts on it; empty for every ANV line.
    AnvItem {
        value: String,
    },
    /// Charges of this subscription id; empty while none is chosen.
    Subscription {
        value: String,
    },
    /// Lines that count under an ANV item, subscription charges included, with no document linked yet.
    NoReceipt,
    /// Without ignored lines and transfers.
    NotIgnored,
}

/// What a line was decided as, beyond its own row, for the conditions on it.
pub struct LineFacts<'a> {
    pub status: LineStatus,
    /// The ANV item: the decision's, else its subscription's.
    pub item_key: Option<&'a str>,
    pub subscription_id: Option<&'a str>,
    pub has_receipt: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LineFilter {
    /// Only the lines still waiting for a decision: the header's toggle.
    pub open: bool,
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
    fn keeps(&self, t: &TransactionRow, facts: &LineFacts, today: NaiveDate) -> bool {
        match self {
            Self::Direction { value } => match value {
                Direction::Incoming => t.cents > 0,
                Direction::Outgoing => t.cents < 0,
            },
            Self::AnvItem { value } => {
                facts.item_key.is_some()
                    && (value.is_empty() || facts.item_key == Some(value.as_str()))
            }
            Self::Subscription { value } => {
                value.is_empty() || facts.subscription_id == Some(value.as_str())
            }
            Self::NoReceipt => facts.item_key.is_some() && !facts.has_receipt,
            Self::NotIgnored => !matches!(facts.status, LineStatus::Ignored | LineStatus::Transfer),
            Self::Account { ids } => ids.is_empty() || ids.contains(&t.account_id),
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
    pub fn keeps(&self, t: &TransactionRow, facts: &LineFacts, today: NaiveDate) -> bool {
        (!self.open || facts.status == LineStatus::Review)
            && self.conditions.iter().all(|c| c.keeps(t, facts, today))
    }

    /// Whether anything narrows the list, so a statement without kept lines is left out.
    pub fn narrows(&self) -> bool {
        self.open || !self.conditions.is_empty()
    }
}

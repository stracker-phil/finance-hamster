//! One bank line as the Account page shows it, with how it was decided.

use serde::Serialize;
use ts_rs::TS;

use super::store::TransactionRow;
use crate::date::{self, DateOrder};
use crate::documents::payments::LinkedDocument;
use crate::money::{Money, format_money, format_signed};
use crate::rules::ItemOption;
use crate::rules::store::{Action, DecisionRow};
use crate::settings::NumberFormat;
use crate::tr;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LineView {
    pub id: String,
    /// `10 Nov`.
    pub date: String,
    /// The merchant, the counterparty or the booking text.
    pub title: String,
    /// The foreign amount of a card payment, `USD 24.00`.
    pub original: Option<String>,
    /// `−€22.48`, `+€2,850.00`.
    pub amount: String,
    pub credit: bool,
    pub transfer: bool,
    pub status: LineStatus,
    /// `Books & magazines`, `Ignored by rule`, `Waiting for review`.
    pub note: Option<String>,
    /// What the line was decided as, for changing it: the action (Ignore while undecided), the item of an ANV
    /// line, the subscription of a charge.
    pub action: Action,
    pub item_key: Option<String>,
    pub subscription_id: Option<String>,
    /// The documents linked to the line as their payment.
    pub documents: Vec<LinkedDocument>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum LineStatus {
    Review,
    Anv,
    Subscription,
    Ignored,
    Transfer,
}

pub(super) fn status(
    t: &TransactionRow,
    decision: Option<&DecisionRow>,
    items: &[ItemOption],
) -> (LineStatus, Option<String>) {
    let Some(d) = decision else {
        return (
            LineStatus::Review,
            Some(tr!("Waiting for review", "Wartet auf Prüfung")),
        );
    };
    match d.kind {
        Action::Anv => {
            let label = d
                .item_key
                .as_ref()
                .and_then(|key| items.iter().find(|i| &i.key == key))
                .map(|i| i.label.clone());
            (LineStatus::Anv, label)
        }
        Action::Subscription => (LineStatus::Subscription, None),
        Action::Ignore
            if t.transfer || d.rule_id.as_deref() == Some(crate::rules::TRANSFERS_ID) =>
        {
            (LineStatus::Transfer, None)
        }
        Action::Ignore => {
            let text = if d.by_hand() {
                tr!("Ignored", "Ignoriert")
            } else {
                tr!("Ignored by rule", "Per Regel ignoriert")
            };
            (LineStatus::Ignored, Some(text))
        }
    }
}

/// `10 Nov` from a stored `YYYY-MM-DD`; empty when unreadable.
pub(super) fn day_month_or_empty(iso: &str, order: DateOrder) -> String {
    date::parse(iso)
        .map(|d| date::day_month(d, order))
        .unwrap_or_default()
}

pub(super) fn line_view(
    t: TransactionRow,
    decision: Option<&DecisionRow>,
    documents: Vec<LinkedDocument>,
    items: &[ItemOption],
    format: NumberFormat,
    order: DateOrder,
) -> LineView {
    let (line_status, note) = status(&t, decision, items);
    let title = t.merchant.or(t.counterparty).unwrap_or(t.text);
    let original = match (t.original_cents, t.original_currency) {
        (Some(cents), Some(currency)) => Some(format_money(&Money { cents, currency }, format)),
        _ => None,
    };
    LineView {
        date: day_month_or_empty(&t.value_date, order),
        title,
        original,
        amount: format_signed(&Money::eur(t.cents), format),
        credit: t.cents > 0,
        transfer: t.transfer,
        status: line_status,
        note,
        action: decision.map_or(Action::Ignore, |d| d.kind),
        item_key: decision.and_then(|d| d.item_key.clone()),
        subscription_id: decision.and_then(|d| d.subscription_id.clone()),
        documents,
        id: t.id,
    }
}

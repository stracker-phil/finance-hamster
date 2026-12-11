//! Which waiting lines Review shows: of one account only (ADR 0084), and only those the Account page's filter
//! kept when Review started from a filtered list.

use chrono::NaiveDate;
use serde::Serialize;
use ts_rs::TS;

use crate::accounts::AccountRow;
use crate::statements::line_filter::{LineFacts, LineFilter, texts};
use crate::statements::line_view::LineStatus;
use crate::statements::store::TransactionRow;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ReviewAccount {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub struct Scope {
    pub account: Option<String>,
    /// The Account page's filter text and filter; empty ones keep every line.
    pub query: String,
    pub filter: LineFilter,
    /// For the filter's "in the last days".
    pub today: NaiveDate,
}

impl Scope {
    pub fn account(id: Option<&str>) -> Scope {
        Scope {
            account: id.map(str::to_string),
            ..Scope::default()
        }
    }

    /// Whether an undecided line is one Review shows.
    pub fn keeps(&self, t: &TransactionRow) -> bool {
        let undecided = LineFacts {
            status: LineStatus::Review,
            item_key: None,
            subscription_id: None,
            has_receipt: false,
        };
        self.account.as_deref().is_none_or(|id| t.account_id == id)
            && crate::filter::Filter::new(&self.query).keeps(texts(t))
            && self.filter.keeps(t, &undecided, self.today)
    }
}

/// The accounts with `undecided` lines in the account list's order, and the chosen `account` even without any.
pub fn accounts_with_waiting(
    accounts: &[AccountRow],
    undecided: &[&TransactionRow],
    account: Option<&str>,
) -> Vec<ReviewAccount> {
    accounts
        .iter()
        .filter(|a| {
            account == Some(a.id.as_str()) || undecided.iter().any(|t| t.account_id == a.id)
        })
        .map(|a| ReviewAccount {
            id: a.id.clone(),
            name: a.name.clone(),
        })
        .collect()
}

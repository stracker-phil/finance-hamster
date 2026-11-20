//! Narrowing Review to one account (ADR 0084).

use serde::Serialize;
use ts_rs::TS;

use crate::accounts::AccountRow;
use crate::statements::store::TransactionRow;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ReviewAccount {
    pub id: String,
    pub name: String,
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

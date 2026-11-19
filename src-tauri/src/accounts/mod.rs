//! Bank accounts: name, bank, IBAN, whether it is one of the owner's own (transfers between own accounts
//! never count twice) and the days its statements must cover (ADR 0074). The IBAN is stored whole, to match
//! statements, and shown masked.

pub mod commands;

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::date;
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::tr;

pub const TABLE: &str = "accounts";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AccountRow {
    pub id: String,
    pub name: String,
    pub bank: String,
    /// Upper case, without spaces.
    pub iban: String,
    pub own: bool,
    pub created_at: i64,
    /// What other accounts' statements print for this one (`Haushaltskonto`); None when not set.
    #[serde(default)]
    pub statement_name: Option<String>,
    /// `YYYY-MM-DD`: the first day statements must cover; None counts from January 1 of the first
    /// statement's year.
    #[serde(default)]
    pub opened_on: Option<String>,
    /// `YYYY-MM-DD`: the last day statements must cover.
    #[serde(default)]
    pub closed_on: Option<String>,
}

/// An account as the page shows it.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Account {
    pub id: String,
    pub name: String,
    pub bank: String,
    /// `AT•• •••• 0001`.
    pub iban_masked: String,
    pub own: bool,
    pub statement_name: Option<String>,
    pub opened_on: Option<String>,
    pub closed_on: Option<String>,
}

#[derive(Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct NewAccount {
    pub name: String,
    pub bank: String,
    pub iban: String,
    pub own: bool,
    #[serde(default)]
    pub statement_name: Option<String>,
    #[serde(default)]
    pub opened_on: Option<String>,
    #[serde(default)]
    pub closed_on: Option<String>,
}

/// The fields to change; the IBAN stays, as statements are matched by it.
#[derive(Deserialize, Clone, Debug, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct AccountEdit {
    pub name: String,
    pub bank: String,
    pub own: bool,
    #[serde(default)]
    pub statement_name: Option<String>,
    #[serde(default)]
    pub opened_on: Option<String>,
    #[serde(default)]
    pub closed_on: Option<String>,
}

/// Upper case without spaces, when it has a valid IBAN check sum.
pub fn normalize_iban(text: &str) -> Option<String> {
    let iban: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    let shape = (15..=34).contains(&iban.len())
        && iban.chars().all(|c| c.is_ascii_alphanumeric())
        && iban[..2].chars().all(|c| c.is_ascii_alphabetic())
        && iban[2..4].chars().all(|c| c.is_ascii_digit());
    if !shape {
        return None;
    }
    let rearranged = iban[4..].chars().chain(iban[..4].chars());
    let mut remainder = 0u32;
    for c in rearranged {
        let value = c.to_digit(36)?;
        remainder = if value < 10 {
            (remainder * 10 + value) % 97
        } else {
            (remainder * 100 + value) % 97
        };
    }
    (remainder == 1).then_some(iban)
}

/// The country code and the last four digits: `AT•• •••• 0001`.
pub fn mask_iban(iban: &str) -> String {
    let country = iban.get(..2).unwrap_or_default();
    let last = iban.get(iban.len().saturating_sub(4)..).unwrap_or_default();
    format!("{country}•• •••• {last}")
}

fn view(row: AccountRow) -> Account {
    Account {
        iban_masked: mask_iban(&row.iban),
        id: row.id,
        name: row.name,
        bank: row.bank,
        own: row.own,
        statement_name: row.statement_name,
        opened_on: row.opened_on,
        closed_on: row.closed_on,
    }
}

/// Trimmed, None when empty.
fn optional(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

const COLUMNS: &str = "id, name, bank, iban, own, created_at, statement_name, opened_on, closed_on";

fn from_sql(row: &rusqlite::Row) -> rusqlite::Result<AccountRow> {
    Ok(AccountRow {
        id: row.get(0)?,
        name: row.get(1)?,
        bank: row.get(2)?,
        iban: row.get(3)?,
        own: row.get(4)?,
        created_at: row.get(5)?,
        statement_name: row.get(6)?,
        opened_on: row.get(7)?,
        closed_on: row.get(8)?,
    })
}

pub fn rows(conn: &Connection) -> AppResult<Vec<AccountRow>> {
    let mut query = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM {TABLE} ORDER BY created_at, name"
    ))?;
    let rows = query.query_map([], from_sql)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn row(conn: &Connection, id: &str) -> AppResult<Option<AccountRow>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM {TABLE} WHERE id = ?"),
            [id],
            from_sql,
        )
        .optional()?)
}

/// Every account in the order it was added.
pub fn list(db: &Db) -> AppResult<Vec<Account>> {
    Ok(db.read(rows)?.into_iter().map(view).collect())
}

fn required_name(value: &str) -> AppResult<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::InvalidField {
            field: "account.name".into(),
            message: tr!("The name can't be empty", "Der Name darf nicht leer sein"),
        });
    }
    Ok(value.to_string())
}

/// Parses the opening and closing days; blank is None. The closing day can't come before the opening day.
fn validated_days(
    opened: Option<String>,
    closed: Option<String>,
) -> AppResult<(Option<NaiveDate>, Option<NaiveDate>)> {
    let day = |value: Option<String>, field: &str| -> AppResult<Option<NaiveDate>> {
        match optional(value) {
            None => Ok(None),
            Some(text) => date::parse(&text)
                .map(Some)
                .ok_or_else(|| AppError::InvalidField {
                    field: field.into(),
                    message: tr!("This isn't a date", "Das ist kein Datum"),
                }),
        }
    };
    let (opened, closed) = (
        day(opened, "account.openedOn")?,
        day(closed, "account.closedOn")?,
    );
    if let (Some(opened), Some(closed)) = (opened, closed)
        && closed < opened
    {
        return Err(AppError::InvalidField {
            field: "account.closedOn".into(),
            message: tr!(
                "The account can't close before it opened",
                "Das Konto kann nicht vor seiner Eröffnung geschlossen werden"
            ),
        });
    }
    Ok((opened, closed))
}

pub fn add(db: &Db, input: NewAccount, now: i64) -> AppResult<(Account, Written)> {
    let name = required_name(&input.name)?;
    let iban = normalize_iban(&input.iban).ok_or_else(|| AppError::InvalidField {
        field: "account.iban".into(),
        message: tr!("This isn't a valid IBAN", "Das ist keine gültige IBAN"),
    })?;
    let (opened_on, closed_on) = validated_days(input.opened_on, input.closed_on)?;
    if db.read(rows)?.iter().any(|a| a.iban == iban) {
        return Err(AppError::InvalidField {
            field: "account.iban".into(),
            message: tr!(
                "An account with this IBAN exists",
                "Ein Konto mit dieser IBAN gibt es schon"
            ),
        });
    }
    let row = AccountRow {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.clone(),
        bank: input.bank.trim().to_string(),
        iban,
        own: input.own,
        created_at: now,
        statement_name: optional(input.statement_name),
        opened_on: opened_on.map(date::iso),
        closed_on: closed_on.map(date::iso),
    };
    let op = Op::new(
        tr!("Add Account {name}", "Konto {name} hinzufügen"),
        vec![Change::insert(TABLE, &row)?],
    );
    let written = db.write(op, Source::Ui)?;
    Ok((view(row), written))
}

pub fn edit(db: &Db, id: &str, input: AccountEdit) -> AppResult<Written> {
    let before = db
        .read(|c| row(c, id))?
        .ok_or_else(|| AppError::NotFound(tr!("No account {id}", "Kein Konto {id}")))?;
    let name = required_name(&input.name)?;
    let (opened_on, closed_on) = validated_days(input.opened_on, input.closed_on)?;
    let after = AccountRow {
        name,
        bank: input.bank.trim().to_string(),
        own: input.own,
        statement_name: optional(input.statement_name),
        opened_on: opened_on.map(date::iso),
        closed_on: closed_on.map(date::iso),
        ..before.clone()
    };
    let mut changes = vec![Change::update(TABLE, &before, &after)?];
    // Which lines are transfers between own accounts follows the accounts; the rules decide them again.
    if (before.own, &before.statement_name) != (after.own, &after.statement_name) {
        let accounts: Vec<AccountRow> = db
            .read(rows)?
            .into_iter()
            .map(|a| if a.id == after.id { after.clone() } else { a })
            .collect();
        let own = crate::rules::apply::own_of(accounts);
        let now = chrono::Utc::now().timestamp_millis();
        changes.extend(db.read(|c| crate::rules::apply::changes_with_own(c, &own, now))?);
    }
    let op = Op::new(
        tr!("Edit Account {}", "Konto {} bearbeiten", after.name),
        changes,
    );
    db.write(op, Source::Ui)
}

#[cfg(test)]
mod tests;

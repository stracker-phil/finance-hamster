//! Monthly payslips (ADR 0055, ADR 0062, ADR 0063): what the salary line on the bank statement doesn't show,
//! typed from the PDF. One per year and month; every value is the month's own. The sum of the home office days
//! answers the year's question only once all twelve months have them, and never over a typed answer.

pub mod check;
pub mod commands;
pub mod edit;
pub mod guess;
pub mod view;

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;

pub const PAYSLIPS: &str = "payslips";

/// The year's question the payslips answer.
pub const TELEWORK_QUESTION: &str = "telearbeitstage";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PayslipRow {
    pub id: String,
    pub year: i32,
    pub month: u32,
    /// Under the data folder; None for a payslip typed without its PDF.
    pub file: Option<String>,
    pub file_hash: Option<String>,
    pub gross: Option<i64>,
    pub social: Option<i64>,
    pub tax: Option<i64>,
    pub net: Option<i64>,
    pub payout: Option<i64>,
    pub home_office_days: Option<i64>,
    pub note: String,
    pub created_at: i64,
}

impl PayslipRow {
    /// As typed, else gross minus social insurance and income tax.
    pub fn net_or_default(&self) -> Option<i64> {
        self.net
            .or_else(|| Some(self.gross? - self.social.unwrap_or(0) - self.tax.unwrap_or(0)))
    }

    /// As typed, else the net.
    pub fn payout_or_default(&self) -> Option<i64> {
        self.payout.or_else(|| self.net_or_default())
    }
}

const COLUMNS: &str = "id, year, month, file, file_hash, gross, social, tax, net, payout, home_office_days, \
                       note, created_at";

fn read_row(r: &rusqlite::Row) -> rusqlite::Result<PayslipRow> {
    Ok(PayslipRow {
        id: r.get(0)?,
        year: r.get(1)?,
        month: r.get(2)?,
        file: r.get(3)?,
        file_hash: r.get(4)?,
        gross: r.get(5)?,
        social: r.get(6)?,
        tax: r.get(7)?,
        net: r.get(8)?,
        payout: r.get(9)?,
        home_office_days: r.get(10)?,
        note: r.get(11)?,
        created_at: r.get(12)?,
    })
}

/// The year's payslips by month.
pub fn payslips(conn: &Connection, year: i32) -> AppResult<Vec<PayslipRow>> {
    let mut query = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM {PAYSLIPS} WHERE year = ? ORDER BY month"
    ))?;
    let rows = query.query_map([year], read_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn payslip(conn: &Connection, id: &str) -> AppResult<Option<PayslipRow>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM {PAYSLIPS} WHERE id = ?"),
            [id],
            read_row,
        )
        .optional()?)
}

/// The home office days of `year` through `month`, summed over its payslips; None while none has them.
pub fn home_office_days_through(
    conn: &Connection,
    year: i32,
    month: u32,
) -> AppResult<Option<i64>> {
    Ok(sum_home_office_days(
        payslips(conn, year)?.iter().filter(|p| p.month <= month),
    ))
}

/// None while no payslip has home office days.
fn sum_home_office_days<'a>(rows: impl Iterator<Item = &'a PayslipRow>) -> Option<i64> {
    rows.filter_map(|p| p.home_office_days).reduce(|a, b| a + b)
}

/// The year's home office days as its payslips give them.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeOffice {
    pub days: i64,
    /// The months whose payslip has days, in order.
    pub months: Vec<u32>,
}

impl HomeOffice {
    /// Every month from January to December has a payslip with days, so the sum is the year's.
    pub fn complete(&self) -> bool {
        self.months.len() == 12
    }

    /// The first month without days.
    pub fn first_missing(&self) -> Option<u32> {
        (1..=12).find(|m| !self.months.contains(m))
    }
}

/// None while no payslip of `year` has home office days.
pub fn home_office(conn: &Connection, year: i32) -> AppResult<Option<HomeOffice>> {
    let rows = payslips(conn, year)?;
    Ok(sum_home_office_days(rows.iter()).map(|days| HomeOffice {
        days,
        months: rows
            .iter()
            .filter(|p| p.home_office_days.is_some())
            .map(|p| p.month)
            .collect(),
    }))
}

/// The home office days of `year`, summed over its payslips, with the latest month that has them.
pub fn home_office_days(conn: &Connection, year: i32) -> AppResult<Option<(u32, i64)>> {
    let rows = payslips(conn, year)?;
    let latest = rows.iter().rev().find(|p| p.home_office_days.is_some());
    Ok(latest
        .zip(sum_home_office_days(rows.iter()))
        .map(|(p, days)| (p.month, days)))
}

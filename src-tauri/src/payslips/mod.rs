//! Payslips (ADR 0055, ADR 0062, ADR 0063, ADR 0067): what the salary line on the bank statement doesn't show,
//! typed from the PDF. One per year and month; every value is the month's own. The annual payslip (L16) is the
//! year's month 13 and, once there, gives the year's values. Without it, the sum of the home office days
//! answers the year's question only once all twelve months have them, and never over a typed answer.

pub mod bank;
pub mod check;
pub mod commands;
pub mod edit;
pub mod form_view;
pub mod guess;
pub mod view;

#[cfg(test)]
mod bank_tests;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;

pub const PAYSLIPS: &str = "payslips";

/// The year's question the payslips answer.
pub const TELEWORK_QUESTION: &str = "telearbeitstage";

/// The month the annual payslip (Lohnzettel L16) is stored under, after December.
pub const ANNUAL: u32 = 13;

/// `July`, or `Annual payslip (L16)` for the year's month 13.
pub fn period_name(month: u32) -> String {
    if month == ANNUAL {
        crate::tr!("Annual payslip (L16)", "Jahreslohnzettel (L16)")
    } else {
        crate::date::month_name(month).to_string()
    }
}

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
    pub fn is_annual(&self) -> bool {
        self.month == ANNUAL
    }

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

/// The year's payslips by month, the annual one last.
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

/// The year's annual payslip (L16), if typed or added.
pub fn annual(conn: &Connection, year: i32) -> AppResult<Option<PayslipRow>> {
    Ok(payslips(conn, year)?
        .into_iter()
        .find(PayslipRow::is_annual))
}

/// The year's monthly payslips, without the annual one.
pub fn monthly(conn: &Connection, year: i32) -> AppResult<Vec<PayslipRow>> {
    let mut rows = payslips(conn, year)?;
    rows.retain(|p| !p.is_annual());
    Ok(rows)
}

/// The home office days of `year` through `month`, summed over its monthly payslips; None while none has them.
pub fn home_office_days_through(
    conn: &Connection,
    year: i32,
    month: u32,
) -> AppResult<Option<i64>> {
    Ok(sum_home_office_days(
        monthly(conn, year)?.iter().filter(|p| p.month <= month),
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
    /// The days come from the annual payslip (L16), which overrides the months and a typed answer.
    pub annual: bool,
}

impl HomeOffice {
    /// The days are the year's: the L16 has them, or every month from January to December has.
    pub fn complete(&self) -> bool {
        self.annual || self.months.len() == 12
    }

    /// The first month without days.
    pub fn first_missing(&self) -> Option<u32> {
        (1..=12).find(|m| !self.months.contains(m))
    }
}

/// None while no payslip of `year` has home office days. The L16's days, when it has them, else the months' sum.
pub fn home_office(conn: &Connection, year: i32) -> AppResult<Option<HomeOffice>> {
    let rows = monthly(conn, year)?;
    let months = rows
        .iter()
        .filter(|p| p.home_office_days.is_some())
        .map(|p| p.month)
        .collect();
    if let Some(days) = annual(conn, year)?.and_then(|a| a.home_office_days) {
        return Ok(Some(HomeOffice {
            days,
            months,
            annual: true,
        }));
    }
    Ok(sum_home_office_days(rows.iter()).map(|days| HomeOffice {
        days,
        months,
        annual: false,
    }))
}

/// The home office days of `year`, summed over its monthly payslips, with the latest month that has them.
pub fn home_office_days(conn: &Connection, year: i32) -> AppResult<Option<(u32, i64)>> {
    let rows = monthly(conn, year)?;
    let latest = rows.iter().rev().find(|p| p.home_office_days.is_some());
    Ok(latest
        .zip(sum_home_office_days(rows.iter()))
        .map(|(p, days)| (p.month, days)))
}

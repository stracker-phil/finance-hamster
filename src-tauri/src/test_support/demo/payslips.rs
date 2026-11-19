//! The demo payslips: January to June of the demo year, typed without PDFs.

use crate::db::{Change, Db, Op, Source};
use crate::error::AppResult;
use crate::payslips::{PAYSLIPS, PayslipRow};

/// The net paid, equal to the demo statements' salary credit, so each payout finds its bank line.
const SALARY: i64 = 285_000;

/// Home office days of each month.
const HOME_OFFICE_DAYS: [i64; 6] = [8, 8, 9, 8, 8, 9];

/// Adds the demo payslips to `year`; returns how many ops it wrote.
pub fn seed(db: &Db, year: i32, now: i64) -> AppResult<usize> {
    let changes = HOME_OFFICE_DAYS
        .iter()
        .zip(1..)
        .map(|(days, month)| {
            Change::insert(
                PAYSLIPS,
                &PayslipRow {
                    id: format!("demo-payslip-{month}"),
                    year,
                    month,
                    file: None,
                    file_hash: None,
                    gross: Some(414_000),
                    social: Some(74_810),
                    tax: Some(54_190),
                    net: Some(SALARY),
                    payout: Some(SALARY),
                    home_office_days: Some(*days),
                    note: String::new(),
                    created_at: now,
                },
            )
        })
        .collect::<AppResult<Vec<_>>>()?;
    db.write(Op::new("Add the demo payslips", changes), Source::Seed)?;
    Ok(1)
}

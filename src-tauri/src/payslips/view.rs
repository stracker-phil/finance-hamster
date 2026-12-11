//! The payslips as the window shows them: the year's twelve months and its annual payslip (L16) with the year's
//! sums.

use chrono::Datelike;
use serde::Serialize;
use ts_rs::TS;

use super::bank::Bank;
use super::check::{PayslipCheck, annual_check};
use super::edit::PayslipAmount;
use super::{ANNUAL, PAYSLIPS, PayslipRow, home_office_days, payslips, period_name};
use crate::date::month_name;
use crate::db::Db;
use crate::error::AppResult;
use crate::settings::NumberFormat;
use crate::taxyears::{self, YearState};
use crate::year::facts::eur;

/// One month of the year's payslip panel.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipMonth {
    pub month: u32,
    pub name: String,
    /// None while the month has no payslip.
    pub id: Option<String>,
    /// None without a payslip and for the L16, which prints none.
    pub payout: Option<String>,
    /// The payout against the bank statements (ADR 0068); None where there is no payout.
    pub bank: Option<PayslipCheck>,
    pub bank_note: String,
    pub has_pdf: bool,
}

/// A labelled value of the year: the L16's when it has one, else the months' sum.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipTotal {
    pub label: String,
    pub value: String,
    /// The L16's value against the twelve months; None without an L16 or before all twelve have the value.
    pub check: Option<PayslipCheck>,
    pub check_note: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipsYear {
    pub year: i32,
    pub open: bool,
    /// January to December, then the annual payslip (month 13) once it exists or the year is over.
    pub months: Vec<PayslipMonth>,
    pub totals: Vec<PayslipTotal>,
    /// `122 days · as of July`, `201 days · L16`; None while no payslip has them.
    pub home_office_days: Option<String>,
    /// `10 of 12 payslips`, `12 of 12 payslips · L16`.
    pub count: String,
}
pub(super) const AMOUNTS: [PayslipAmount; 5] = [
    PayslipAmount::Gross,
    PayslipAmount::Social,
    PayslipAmount::Tax,
    PayslipAmount::Net,
    PayslipAmount::Payout,
];

pub(super) fn value(row: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Gross => row.gross,
        PayslipAmount::Social => row.social,
        PayslipAmount::Tax => row.tax,
        PayslipAmount::Net => row.net,
        PayslipAmount::Payout => row.payout,
    }
}

/// The value as typed or, for net and payout, its default.
pub(super) fn value_or_default(row: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Net => row.net_or_default(),
        PayslipAmount::Payout => row.payout_or_default(),
        _ => value(row, name),
    }
}

/// The L16's value for the year's sidebar. It prints no net, so the net is Brutto − SV − LSt once all three are
/// typed; a half-typed L16 never mixes into a net.
fn annual_value(annual: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Net => Some(annual.gross? - annual.social? - annual.tax?),
        PayslipAmount::Payout => None,
        _ => value(annual, name),
    }
}
pub(super) fn label(name: PayslipAmount) -> String {
    match name {
        PayslipAmount::Gross => crate::tr!("Gross", "Brutto"),
        PayslipAmount::Social => crate::tr!("Social insurance", "Sozialversicherung"),
        PayslipAmount::Tax => crate::tr!("Income tax", "Lohnsteuer"),
        PayslipAmount::Net => crate::tr!("Net", "Netto"),
        PayslipAmount::Payout => crate::tr!("Payout", "Auszahlung"),
    }
}
pub(super) fn is_open(db: &Db, year: i32) -> AppResult<bool> {
    Ok(db
        .read(|c| taxyears::row(c, year))?
        .is_some_and(|r| r.state == YearState::Open))
}

pub fn year_view(db: &Db, year: i32, format: NumberFormat) -> AppResult<PayslipsYear> {
    let bank = db.read(Bank::load)?;
    year_view_with(db, year, format, &bank)
}

fn year_view_with(
    db: &Db,
    year: i32,
    format: NumberFormat,
    bank: &Bank,
) -> AppResult<PayslipsYear> {
    let rows = db.read(|c| payslips(c, year))?;
    let (annual, monthly): (Vec<&PayslipRow>, Vec<&PayslipRow>) =
        rows.iter().partition(|p| p.is_annual());
    let annual = annual.first().copied();
    let year_over = year < chrono::Local::now().date_naive().year();
    let last = if annual.is_some() || year_over {
        ANNUAL
    } else {
        12
    };
    let months = (1..=last)
        .map(|month| {
            let row = rows.iter().find(|p| p.month == month);
            let (bank, bank_note) = row
                .and_then(|p| bank.check(p, format))
                .map_or((None, String::new()), |(c, n)| (Some(c), n));
            PayslipMonth {
                month,
                name: period_name(month),
                id: row.map(|p| p.id.clone()),
                payout: row
                    .filter(|p| !p.is_annual())
                    .and_then(PayslipRow::payout_or_default)
                    .map(|c| eur(c, format)),
                bank,
                bank_note,
                has_pdf: row.is_some_and(|p| p.file.is_some()),
            }
        })
        .collect();
    let monthly: Vec<PayslipRow> = monthly.into_iter().cloned().collect();
    let totals = AMOUNTS
        .iter()
        .filter(|name| **name != PayslipAmount::Payout)
        .map(|name| {
            let sum = || {
                monthly
                    .iter()
                    .filter_map(|p| value_or_default(p, *name))
                    .sum()
            };
            let (check, check_note) = annual
                .and_then(|a| annual_check(a, &monthly, *name, format))
                .map_or((None, String::new()), |(c, n)| (Some(c), n));
            PayslipTotal {
                label: label(*name),
                value: eur(
                    annual
                        .and_then(|a| annual_value(a, *name))
                        .unwrap_or_else(sum),
                    format,
                ),
                check,
                check_note,
            }
        })
        .collect();
    let home_office_days = match annual.and_then(|a| a.home_office_days) {
        Some(days) => Some(crate::tr!("{days} days · L16", "{days} Tage · L16")),
        None => db
            .read(|c| home_office_days(c, year))?
            .map(|(month, days)| {
                crate::tr!(
                    "{days} days · as of {}",
                    "{days} Tage · Stand {}",
                    month_name(month)
                )
            }),
    };
    let filled = monthly.len();
    let count = crate::tr!("{filled} of 12 payslips", "{filled} von 12 Lohnzetteln");
    Ok(PayslipsYear {
        year,
        open: is_open(db, year)?,
        months,
        totals,
        home_office_days,
        count: if annual.is_some() {
            format!("{count} · L16")
        } else {
            count
        },
    })
}

/// Every year with a payslip or an open tax year for Dokumente → Lohnzettel, newest first like the other
/// document lists: years, and inside a year the L16, then December to January. A month that hasn't come yet
/// shows only once it has a payslip; the current month counts as come, since its payslip arrives within it.
/// `query` keeps the months whose year, month name or payout contain each of its words, ignoring case; a year
/// without such a month is left out.
pub fn list(db: &Db, query: &str, format: NumberFormat) -> AppResult<Vec<PayslipsYear>> {
    let today = chrono::Local::now().date_naive();
    let bank = db.read(Bank::load)?;
    let mut years: Vec<i32> = db.read(|c| {
        let mut query = c.prepare(&format!("SELECT DISTINCT year FROM {PAYSLIPS}"))?;
        let rows = query.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<Vec<i32>, _>>()?)
    })?;
    years.extend(
        db.read(taxyears::rows)?
            .into_iter()
            .filter(|r| r.state == YearState::Open)
            .map(|r| r.year),
    );
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    let query = crate::filter::fold(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut views = Vec::new();
    for y in years {
        let mut view = year_view_with(db, y, format, &bank)?;
        let come = match y.cmp(&today.year()) {
            std::cmp::Ordering::Less => ANNUAL,
            std::cmp::Ordering::Equal => today.month(),
            std::cmp::Ordering::Greater => 0,
        };
        view.months.reverse();
        view.months.retain(|m| {
            if m.id.is_none() && m.month > come {
                return false;
            }
            let text = crate::filter::fold(&format!(
                "{y} {} {}",
                m.name,
                m.payout.as_deref().unwrap_or_default()
            ));
            words.iter().all(|w| text.contains(w))
        });
        if !view.months.is_empty() {
            views.push(view);
        }
    }
    Ok(views)
}

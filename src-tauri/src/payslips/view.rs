//! The payslips as the window shows them: the year's twelve months with their sums, and one payslip's form.

use serde::Serialize;
use ts_rs::TS;

use super::check::{PayslipCheck, check};
use super::edit::PayslipAmount;
use super::{PAYSLIPS, PayslipRow, home_office_days, home_office_days_through, payslip, payslips};
use crate::date::month_name;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::money::format_plain;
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
    pub payout: Option<String>,
    pub has_pdf: bool,
}

/// A labelled sum of the year.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipTotal {
    pub label: String,
    pub value: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipsYear {
    pub year: i32,
    pub open: bool,
    /// January to December, always twelve.
    pub months: Vec<PayslipMonth>,
    pub totals: Vec<PayslipTotal>,
    /// `122 days · as of July`; None while no payslip has them.
    pub home_office_days: Option<String>,
    /// `10 of 12 payslips`.
    pub count: String,
}

/// One amount field of the payslip form.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipField {
    pub name: PayslipAmount,
    pub label: String,
    /// Where on the payslip the value is printed.
    pub hint: String,
    /// As the field shows it; empty while not typed.
    pub value: String,
    /// What an empty field stands for; empty where it has no default.
    pub placeholder: String,
    /// Against the two payslips before; None for net, payout, an empty field or no earlier value.
    pub check: Option<PayslipCheck>,
    /// The check's tooltip: the earlier values it compared with.
    pub check_note: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PayslipView {
    pub id: String,
    pub year: i32,
    pub month: u32,
    /// `Payslip July 2026`.
    pub title: String,
    pub open: bool,
    /// The PDF's hash, None without one; a replaced PDF changes it.
    pub pdf: Option<String>,
    pub amounts: Vec<PayslipField>,
    pub home_office_days: String,
    /// Where the month's days are printed, and the year so far.
    pub home_office_hint: String,
    pub note: String,
    /// January to December, for the month picker.
    pub month_names: Vec<String>,
}

const AMOUNTS: [PayslipAmount; 5] = [
    PayslipAmount::Gross,
    PayslipAmount::Social,
    PayslipAmount::Tax,
    PayslipAmount::Net,
    PayslipAmount::Payout,
];

fn value(row: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Gross => row.gross,
        PayslipAmount::Social => row.social,
        PayslipAmount::Tax => row.tax,
        PayslipAmount::Net => row.net,
        PayslipAmount::Payout => row.payout,
    }
}

/// The value as typed or, for net and payout, its default.
fn value_or_default(row: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Net => row.net_or_default(),
        PayslipAmount::Payout => row.payout_or_default(),
        _ => value(row, name),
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

/// Where the value is printed; empty where the German label already names it.
fn hint(name: PayslipAmount) -> String {
    match name {
        PayslipAmount::Gross => crate::tr!("“Brutto”", ""),
        PayslipAmount::Social => crate::tr!(
            "“SV Beitrag lfd” + “SV Beitrag SZ”; type both with + between",
            "„SV Beitrag lfd“ + „SV Beitrag SZ“; tipp beide mit + dazwischen"
        ),
        PayslipAmount::Tax => crate::tr!(
            "“LSt Beitrag lfd” + “LSt Beitrag SZ”; type both with + between",
            "„LSt Beitrag lfd“ + „LSt Beitrag SZ“; tipp beide mit + dazwischen"
        ),
        PayslipAmount::Net => crate::tr!("“Netto”", ""),
        PayslipAmount::Payout => crate::tr!(
            "“Auszahlung”, the amount on your bank statement",
            "Der Betrag auf dem Kontoauszug"
        ),
    }
}

fn home_office_hint(db: &Db, row: &PayslipRow) -> AppResult<String> {
    let so_far = db.read(|c| home_office_days_through(c, row.year, row.month))?;
    Ok(match so_far {
        Some(days) => crate::tr!(
            "“Homeoffice-Tage” among the pay; {days} in the year so far",
            "„Homeoffice-Tage“ bei den Bezügen; {days} im Jahr bis hier"
        ),
        None => crate::tr!(
            "“Homeoffice-Tage” among the pay, this month only",
            "„Homeoffice-Tage“ bei den Bezügen, nur dieser Monat"
        ),
    })
}

fn is_open(db: &Db, year: i32) -> AppResult<bool> {
    Ok(db
        .read(|c| taxyears::row(c, year))?
        .is_some_and(|r| r.state == YearState::Open))
}

pub fn year_view(db: &Db, year: i32, format: NumberFormat) -> AppResult<PayslipsYear> {
    let rows = db.read(|c| payslips(c, year))?;
    let months = (1..=12)
        .map(|month| {
            let row = rows.iter().find(|p| p.month == month);
            PayslipMonth {
                month,
                name: month_name(month).to_string(),
                id: row.map(|p| p.id.clone()),
                payout: row
                    .and_then(PayslipRow::payout_or_default)
                    .map(|c| eur(c, format)),
                has_pdf: row.is_some_and(|p| p.file.is_some()),
            }
        })
        .collect();
    let totals = AMOUNTS
        .iter()
        .filter(|name| **name != PayslipAmount::Payout)
        .map(|name| PayslipTotal {
            label: label(*name),
            value: eur(
                rows.iter().filter_map(|p| value_or_default(p, *name)).sum(),
                format,
            ),
        })
        .collect();
    let home_office_days = db
        .read(|c| home_office_days(c, year))?
        .map(|(month, days)| {
            crate::tr!(
                "{days} days · as of {}",
                "{days} Tage · Stand {}",
                month_name(month)
            )
        });
    let filled = rows.len();
    Ok(PayslipsYear {
        year,
        open: is_open(db, year)?,
        months,
        totals,
        home_office_days,
        count: crate::tr!("{filled} of 12 payslips", "{filled} von 12 Lohnzetteln"),
    })
}

/// Every year with a payslip or an open tax year, newest first, for Dokumente → Lohnzettel. `query` keeps the
/// months whose year, month name or payout contain each of its words, ignoring case; a year without such a
/// month is left out.
pub fn list(db: &Db, query: &str, format: NumberFormat) -> AppResult<Vec<PayslipsYear>> {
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
        let mut view = year_view(db, y, format)?;
        view.months.retain(|m| {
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

/// The payslips before `row`, newest first, from its year and the one before.
fn earlier_payslips(conn: &rusqlite::Connection, row: &PayslipRow) -> AppResult<Vec<PayslipRow>> {
    let mut earlier: Vec<PayslipRow> = payslips(conn, row.year - 1)?
        .into_iter()
        .chain(payslips(conn, row.year)?)
        .filter(|p| (p.year, p.month) < (row.year, row.month))
        .collect();
    earlier.reverse();
    Ok(earlier)
}

pub fn payslip_view(db: &Db, id: &str, format: NumberFormat) -> AppResult<PayslipView> {
    let row = db.read(|c| payslip(c, id))?.ok_or_else(|| {
        AppError::NotFound(crate::tr!(
            "No such payslip",
            "Diesen Lohnzettel gibt es nicht"
        ))
    })?;
    let earlier = db.read(|c| earlier_payslips(c, &row))?;
    let amounts = AMOUNTS
        .iter()
        .map(|name| {
            let (check, check_note) = match check(&row, &earlier, *name, format) {
                Some((check, note)) => (Some(check), note),
                None => (None, String::new()),
            };
            PayslipField {
                name: *name,
                label: label(*name),
                hint: hint(*name),
                value: value(&row, *name)
                    .map(|c| format_plain(c, format))
                    .unwrap_or_default(),
                placeholder: value_or_default(&row, *name)
                    .filter(|_| value(&row, *name).is_none())
                    .map(|c| format_plain(c, format))
                    .unwrap_or_default(),
                check,
                check_note,
            }
        })
        .collect();
    Ok(PayslipView {
        id: row.id.clone(),
        year: row.year,
        month: row.month,
        title: crate::tr!(
            "Payslip {} {}",
            "Lohnzettel {} {}",
            month_name(row.month),
            row.year
        ),
        open: is_open(db, row.year)?,
        pdf: row.file_hash.clone(),
        amounts,
        home_office_days: row
            .home_office_days
            .map(|d| d.to_string())
            .unwrap_or_default(),
        home_office_hint: home_office_hint(db, &row)?,
        note: row.note,
        month_names: (1..=12).map(|m| month_name(m).to_string()).collect(),
    })
}

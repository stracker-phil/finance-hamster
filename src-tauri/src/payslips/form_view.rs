//! One payslip's form as the window shows it.

use serde::Serialize;
use ts_rs::TS;

use super::bank::Bank;
use super::check::{PayslipCheck, annual_check, check};
use super::edit::PayslipAmount;
use super::view::{AMOUNTS, is_open, label, value, value_or_default};
use super::{ANNUAL, PayslipRow, home_office_days_through, payslip, payslips, period_name};
use crate::date::month_name;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::money::format_plain;
use crate::settings::NumberFormat;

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
    /// Against the two payslips before, the payout against the bank statements; None for an empty field (a net
    /// left to its default included) or nothing to compare with.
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
    /// `Payslip July 2026`, `Annual payslip (L16) 2025`.
    pub title: String,
    pub open: bool,
    /// Above the fields: `This month`, `This year` for the L16.
    pub heading: String,
    /// The PDF's hash, None without one; a replaced PDF changes it.
    pub pdf: Option<String>,
    pub amounts: Vec<PayslipField>,
    pub home_office_days: String,
    /// Where the month's days are printed, and the year so far.
    pub home_office_hint: String,
    pub note: String,
    /// January to December and the annual payslip, for the month picker.
    pub month_names: Vec<String>,
}
/// The L16 prints neither a net nor a payout.
fn on_form(name: PayslipAmount, annual: bool) -> bool {
    !annual || !matches!(name, PayslipAmount::Net | PayslipAmount::Payout)
}
/// Where the value is printed; empty where the German label already names it.
fn hint(name: PayslipAmount, annual: bool) -> String {
    if annual {
        return annual_hint(name);
    }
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

/// Where the L16 prints the value.
fn annual_hint(name: PayslipAmount) -> String {
    match name {
        PayslipAmount::Gross => crate::tr!("“Bruttobezüge” (210)", "„Bruttobezüge“ (210)"),
        PayslipAmount::Social => crate::tr!(
            "“Insgesamt einbehaltene SV-Beiträge”",
            "„Insgesamt einbehaltene SV-Beiträge“"
        ),
        PayslipAmount::Tax => crate::tr!(
            "“Insgesamt einbehaltene Lohnsteuer”",
            "„Insgesamt einbehaltene Lohnsteuer“"
        ),
        PayslipAmount::Net | PayslipAmount::Payout => String::new(),
    }
}

fn home_office_hint(db: &Db, row: &PayslipRow) -> AppResult<String> {
    if row.is_annual() {
        return Ok(crate::tr!(
            "“Telearbeitstage”, the whole year; they answer the tax year's question",
            "„Telearbeitstage“, das ganze Jahr; sie beantworten die Frage des Steuerjahres"
        ));
    }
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
/// The payslips before `row`, newest first, from its year and the one before.
fn earlier_payslips(conn: &rusqlite::Connection, row: &PayslipRow) -> AppResult<Vec<PayslipRow>> {
    let mut earlier: Vec<PayslipRow> = payslips(conn, row.year - 1)?
        .into_iter()
        .chain(payslips(conn, row.year)?)
        .filter(|p| !p.is_annual() && (p.year, p.month) < (row.year, row.month))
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
    let annual = row.is_annual();
    let earlier = if annual {
        db.read(|c| super::monthly(c, row.year))?
    } else {
        db.read(|c| earlier_payslips(c, &row))?
    };
    let bank = db.read(Bank::load)?;
    let amounts = AMOUNTS
        .iter()
        .filter(|name| on_form(**name, annual))
        .map(|name| {
            let checked = if *name == PayslipAmount::Payout {
                bank.check(&row, format)
            } else if annual {
                annual_check(&row, &earlier, *name, format)
            } else {
                check(&row, &earlier, *name, format)
            };
            let (check, check_note) = match checked {
                Some((check, note)) => (Some(check), note),
                None => (None, String::new()),
            };
            PayslipField {
                name: *name,
                label: label(*name),
                hint: hint(*name, annual),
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
        title: if annual {
            format!("{} {}", period_name(ANNUAL), row.year)
        } else {
            crate::tr!(
                "Payslip {} {}",
                "Lohnzettel {} {}",
                month_name(row.month),
                row.year
            )
        },
        open: is_open(db, row.year)?,
        heading: if annual {
            crate::tr!("This year", "Dieses Jahr")
        } else {
            crate::tr!("This month", "Dieser Monat")
        },
        pdf: row.file_hash.clone(),
        amounts,
        home_office_days: row
            .home_office_days
            .map(|d| d.to_string())
            .unwrap_or_default(),
        home_office_hint: home_office_hint(db, &row)?,
        note: row.note,
        month_names: (1..=ANNUAL).map(period_name).collect(),
    })
}

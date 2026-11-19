//! A payslip's payout against the bank statements (ADR 0068): ✓ when a credit, or two from the same sender, equal
//! it between the 15th of its month and the 15th of the next; ⚠ otherwise, saying whether a statement is still
//! missing, the employer paid another amount, or nothing came. The employer is the sender of the most exact
//! matches, learned without setup.

use std::collections::HashMap;

use chrono::{Months, NaiveDate};
use rusqlite::Connection;

use super::check::PayslipCheck;
use super::{PAYSLIPS, PayslipRow};
use crate::date::{DateOrder, day_month_year};
use crate::error::AppResult;
use crate::money::format_plain;
use crate::settings::NumberFormat;
use crate::statements::store::{STATEMENTS, TransactionRow, all_transactions, statements_of};
use crate::statements::view::ranges;

/// What the payouts are checked against: the credits, every account's statement periods (sorted) and the
/// employer with the accounts it pays into.
pub struct Bank {
    credits: Vec<TransactionRow>,
    periods: HashMap<String, Vec<(NaiveDate, NaiveDate)>>,
    employer: Option<String>,
    employer_accounts: Vec<String>,
}

/// The sender a credit is told apart by: its IBAN, else its name.
fn sender(line: &TransactionRow) -> Option<&str> {
    line.counterparty_iban
        .as_deref()
        .or(line.counterparty.as_deref())
}

fn sender_name(line: &TransactionRow) -> String {
    line.counterparty
        .clone()
        .or_else(|| line.counterparty_iban.clone())
        .unwrap_or_else(|| line.text.clone())
}

/// The 15th of the payslip's month up to the 14th of the next, both included.
fn window(row: &PayslipRow) -> Option<(NaiveDate, NaiveDate)> {
    let start = NaiveDate::from_ymd_opt(row.year, row.month, 15)?;
    let end = start.checked_add_months(Months::new(1))?.pred_opt()?;
    Some((start, end))
}

fn every_payslip(conn: &Connection) -> AppResult<Vec<PayslipRow>> {
    let mut years = conn.prepare(&format!("SELECT DISTINCT year FROM {PAYSLIPS}"))?;
    let years: Vec<i32> = years
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut rows = Vec::new();
    for year in years {
        rows.extend(super::monthly(conn, year)?);
    }
    Ok(rows)
}

/// Every account's covered days, a statement directly following the one before covering the days between them.
fn every_period(conn: &Connection) -> AppResult<HashMap<String, Vec<(NaiveDate, NaiveDate)>>> {
    let mut accounts = conn.prepare(&format!("SELECT DISTINCT account_id FROM {STATEMENTS}"))?;
    let accounts: Vec<String> = accounts
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut periods = HashMap::new();
    for account in accounts {
        let mut days: Vec<(NaiveDate, NaiveDate)> = ranges(&statements_of(conn, &account)?)
            .into_iter()
            .map(|(from, to, _)| (from, to))
            .collect();
        days.sort();
        periods.insert(account, days);
    }
    Ok(periods)
}

impl Bank {
    pub fn load(conn: &Connection) -> AppResult<Bank> {
        let credits: Vec<TransactionRow> = all_transactions(conn)?
            .into_iter()
            .filter(|l| l.cents > 0 && !l.transfer)
            .collect();
        let periods = every_period(conn)?;
        let mut bank = Bank {
            credits,
            periods,
            employer: None,
            employer_accounts: Vec::new(),
        };
        let mut counts: HashMap<String, usize> = HashMap::new();
        for row in every_payslip(conn)? {
            for line in bank.single_matches(&row) {
                if let Some(s) = sender(line) {
                    *counts.entry(s.to_string()).or_default() += 1;
                }
            }
        }
        bank.employer = counts
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(s, _)| s);
        let mut accounts: Vec<String> = bank
            .credits
            .iter()
            .filter(|l| bank.paid_by_employer(l))
            .map(|l| l.account_id.clone())
            .collect();
        accounts.sort();
        accounts.dedup();
        bank.employer_accounts = accounts;
        Ok(bank)
    }

    fn paid_by_employer(&self, line: &TransactionRow) -> bool {
        self.employer.is_some() && sender(line) == self.employer.as_deref()
    }

    fn in_window(&self, row: &PayslipRow) -> Vec<&TransactionRow> {
        let Some((start, end)) = window(row) else {
            return Vec::new();
        };
        self.credits
            .iter()
            .filter(|l| crate::date::parse(&l.value_date).is_some_and(|d| d >= start && d <= end))
            .collect()
    }

    fn single_matches(&self, row: &PayslipRow) -> Vec<&TransactionRow> {
        let Some(payout) = row.payout_or_default() else {
            return Vec::new();
        };
        self.in_window(row)
            .into_iter()
            .filter(|l| l.cents == payout)
            .collect()
    }

    /// Whether one account's statements, end to end, cover the whole window.
    fn covered_by(&self, account: &str, start: NaiveDate, end: NaiveDate) -> bool {
        let Some(periods) = self.periods.get(account) else {
            return false;
        };
        let mut reached = start.pred_opt().unwrap_or(start);
        for &(from, to) in periods {
            if from > reached.succ_opt().unwrap_or(reached) {
                break;
            }
            reached = reached.max(to);
        }
        reached >= end
    }

    /// Covered by one of the accounts the employer pays into, or by any account while the employer is unknown.
    fn covered(&self, start: NaiveDate, end: NaiveDate) -> bool {
        if self.employer_accounts.is_empty() {
            self.periods.keys().any(|a| self.covered_by(a, start, end))
        } else {
            self.employer_accounts
                .iter()
                .any(|a| self.covered_by(a, start, end))
        }
    }

    /// The payout's mark and its tooltip; None for the annual payslip and a payslip without a payout.
    pub fn check(&self, row: &PayslipRow, format: NumberFormat) -> Option<(PayslipCheck, String)> {
        if row.is_annual() {
            return None;
        }
        let payout = row.payout_or_default()?;
        let (start, end) = window(row)?;
        let order = DateOrder::system();
        let lines = self.in_window(row);
        if let Some(line) = lines.iter().find(|l| l.cents == payout) {
            let date = crate::date::parse(&line.value_date)
                .map(|d| day_month_year(d, order))
                .unwrap_or_default();
            let name = sender_name(line);
            return Some((
                PayslipCheck::Same,
                crate::tr!(
                    "Arrived on {date} from {name}",
                    "Am {date} von {name} eingegangen"
                ),
            ));
        }
        for (i, a) in lines.iter().enumerate() {
            for b in &lines[i + 1..] {
                if a.cents + b.cents == payout && sender(a).is_some() && sender(a) == sender(b) {
                    let name = sender_name(a);
                    return Some((
                        PayslipCheck::Same,
                        crate::tr!(
                            "Arrived in two credits from {name}",
                            "In zwei Gutschriften von {name} eingegangen"
                        ),
                    ));
                }
            }
        }
        let (from, to) = (day_month_year(start, order), day_month_year(end, order));
        if !self.covered(start, end) {
            return Some((
                PayslipCheck::Odd,
                crate::tr!(
                    "No bank statement covers {from} – {to} yet",
                    "Noch kein Kontoauszug deckt {from} – {to} ab"
                ),
            ));
        }
        let paid: Vec<&&TransactionRow> =
            lines.iter().filter(|l| self.paid_by_employer(l)).collect();
        let expected = format_plain(payout, format);
        Some((
            PayslipCheck::Odd,
            match paid.first() {
                Some(first) => {
                    let name = sender_name(first);
                    let sum = format_plain(paid.iter().map(|l| l.cents).sum(), format);
                    crate::tr!(
                        "{name} paid {sum} between {from} and {to}, not {expected}",
                        "{name} zahlte {sum} zwischen {from} und {to}, nicht {expected}"
                    )
                }
                None => crate::tr!(
                    "No credit of {expected} between {from} and {to}",
                    "Keine Gutschrift über {expected} zwischen {from} und {to}"
                ),
            },
        ))
    }
}

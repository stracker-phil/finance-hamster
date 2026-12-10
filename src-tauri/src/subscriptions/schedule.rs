//! When a subscription charges next and what it costs per month, always as of today.

use chrono::{Months, NaiveDate};

use super::matcher::plan_on;
use super::store::{PlanRow, SubscriptionRow};
use crate::date;
use crate::statements::store::TransactionRow;

/// A subscription with its plans (oldest first) and its charges (oldest first).
pub struct Running<'a> {
    pub sub: &'a SubscriptionRow,
    pub plans: Vec<&'a PlanRow>,
    pub charges: Vec<&'a TransactionRow>,
}

impl Running<'_> {
    /// The plan in effect today; before the first plan starts, that one.
    pub fn current(&self, today: NaiveDate) -> Option<&PlanRow> {
        plan_on(&self.plans, &date::iso(today))
    }

    /// Where the charges count from, the step of the next charge after it, and the interval in months: the last
    /// charge and one step, or the plan's start and none when there is no charge yet or the plan started after
    /// the last one. None once ended.
    fn series(&self, today: NaiveDate) -> Option<(NaiveDate, u32, u32)> {
        if self.sub.ended_on.is_some() {
            return None;
        }
        let plan = self.current(today)?;
        let months = plan.interval.months();
        let start = date::parse(&plan.start)?;
        Some(match self.charges.last() {
            Some(last) => {
                let last = date::parse(&last.value_date)?;
                if last.checked_add_months(Months::new(months))? >= start {
                    (last, 1, months)
                } else {
                    (start, 0, months)
                }
            }
            None => (start, 0, months),
        })
    }

    /// The last charge plus the plan's interval; with no charge yet, or a plan that started after it, the plan's
    /// start. One never looked for in the statements is never overdue: its next charge still ahead. None once
    /// ended.
    pub fn next_charge(&self, today: NaiveDate) -> Option<NaiveDate> {
        if !self.sub.matched() {
            return self.next_charge_ahead(today);
        }
        let (anchor, step, months) = self.series(today)?;
        anchor.checked_add_months(Months::new(step * months))
    }

    /// The next charge on or after `today`. A charge whose date has passed is taken as made, even while no
    /// statement shows it yet, so the series moves on by the plan's interval, counted from its anchor so a
    /// month-end day keeps its place.
    pub fn next_charge_ahead(&self, today: NaiveDate) -> Option<NaiveDate> {
        let (anchor, step, months) = self.series(today)?;
        (step..)
            .map(|n| anchor.checked_add_months(Months::new(n * months)))
            .find(|date| date.is_none_or(|d| d >= today))
            .flatten()
    }

    /// Euro cents per month, rounded to the cent: the plan's amount in euros, else its last charge's euro amount.
    pub fn monthly_cents(&self, today: NaiveDate) -> Option<i64> {
        let plan = self.current(today)?;
        let cents = if plan.currency == "EUR" {
            plan.cents
        } else {
            self.charges.last()?.cents.abs()
        };
        let months = i64::from(plan.interval.months());
        Some((cents + months / 2) / months)
    }

    /// What one charge costs in euros: the plan's amount, else its last charge's.
    pub fn charge_cents(&self, today: NaiveDate) -> Option<i64> {
        let plan = self.current(today)?;
        if plan.currency == "EUR" {
            Some(plan.cents)
        } else {
            self.charges.last().map(|c| c.cents.abs())
        }
    }
}

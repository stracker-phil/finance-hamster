//! Deciding the lines of an import: the rules first, then the subscriptions' own matching (ADR 0041); a closed
//! tax year only takes a rule's Ignore.

use std::collections::HashSet;

use super::store::{self, TransactionRow};
use crate::db::{Change, Db};
use crate::error::AppResult;
use crate::rules::{self, engine::OwnAccount, store::DecisionRow};
use crate::subscriptions::matcher::{self, Matchers};

/// Read once per import; each statement's lines and charges carry over to the next.
pub(super) struct DecisionInputs {
    rules: Vec<rules::store::RuleRow>,
    own_accounts: Vec<OwnAccount>,
    closed: HashSet<i32>,
    subscriptions: Matchers,
    lines: Vec<TransactionRow>,
    taken: Vec<(String, String)>,
}

impl DecisionInputs {
    pub(super) fn read(db: &Db) -> AppResult<DecisionInputs> {
        let decisions = db.read(rules::store::decisions)?;
        Ok(DecisionInputs {
            rules: db.read(rules::store::rules)?,
            own_accounts: db.read(rules::apply::own_accounts)?,
            closed: db.read(crate::taxyears::closed_years)?,
            subscriptions: db.read(Matchers::load)?,
            lines: db.read(store::all_transactions)?,
            taken: matcher::taken(decisions.values()),
        })
    }

    pub(super) fn own_accounts(&self) -> &[OwnAccount] {
        &self.own_accounts
    }

    /// The decision inserts for one statement's new lines.
    pub(super) fn decide(&mut self, rows: Vec<TransactionRow>, now: i64) -> AppResult<Vec<Change>> {
        let mut decisions = Vec::new();
        let mut changes = Vec::new();
        let mut open = Vec::new();
        for row in rows {
            let ruled = rules::engine::decide(&self.rules, &row, &self.own_accounts, now);
            if crate::taxyears::in_closed(&self.closed, &row.value_date) {
                changes.extend(rules::apply::closed_year_ignore(ruled)?);
                continue;
            }
            match ruled {
                Some(decision) => decisions.push(decision),
                None => open.push(row),
            }
        }
        decisions.extend(self.charges(open, now));
        for decision in &decisions {
            changes.push(Change::insert(rules::store::DECISIONS, decision)?);
        }
        Ok(changes)
    }

    /// The subscription charges among `open`, new lines no rule decided.
    fn charges(&mut self, open: Vec<TransactionRow>, now: i64) -> Vec<DecisionRow> {
        let ids: HashSet<String> = open.iter().map(|t| t.id.clone()).collect();
        self.lines.extend(open);
        self.lines.sort_by(|a, b| a.value_date.cmp(&b.value_date));
        let assigned = self
            .subscriptions
            .assign(&self.lines, &self.taken, |t| ids.contains(&t.id));
        let decided: Vec<DecisionRow> = self
            .lines
            .iter()
            .filter(|t| ids.contains(&t.id))
            .filter_map(|t| assigned.decide(t, now))
            .collect();
        self.taken.extend(matcher::taken(&decided));
        decided
    }
}

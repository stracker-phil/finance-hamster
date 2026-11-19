//! Brings the decisions of every line in line with the rules, the subscriptions' own matching and the claims of
//! linked invoices (ADR 0081); the owner's decisions stay, and a closed tax year only takes a rule's Ignore.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::engine::{self, OwnAccount};
use super::store::{self, Action, DecisionRow, RuleRow};
use crate::accounts;
use crate::db::Change;
use crate::documents::links;
use crate::error::AppResult;
use crate::statements::store::{self as statements, TransactionRow};
use crate::subscriptions::matcher::{self, Matchers};
use crate::taxyears;

pub fn own_accounts(conn: &Connection) -> AppResult<Vec<OwnAccount>> {
    Ok(own_of(accounts::rows(conn)?))
}

/// The own accounts among `rows`.
pub fn own_of(rows: Vec<accounts::AccountRow>) -> Vec<OwnAccount> {
    rows.into_iter()
        .filter(|a| a.own)
        .map(|a| OwnAccount {
            id: a.id,
            iban: a.iban,
            statement_name: a.statement_name,
        })
        .collect()
}

/// One change per line whose decision `rules` change; hand decisions stay.
pub fn changes(conn: &Connection, rules: &[RuleRow], now: i64) -> AppResult<Vec<Change>> {
    changes_except(conn, rules, now, None)
}

/// Like `changes`, leaving out the line `skipped`, which is being decided by hand in the same op.
pub fn changes_except(
    conn: &Connection,
    rules: &[RuleRow],
    now: i64,
    skipped: Option<&str>,
) -> AppResult<Vec<Change>> {
    changes_with(conn, rules, &Matchers::load(conn)?, now, skipped)
}

/// Like `changes_except`, matching `subscriptions` as they will be after the op that carries the changes.
pub fn changes_with(
    conn: &Connection,
    rules: &[RuleRow],
    subscriptions: &Matchers,
    now: i64,
    skipped: Option<&str>,
) -> AppResult<Vec<Change>> {
    changes_stored(
        conn,
        rules,
        subscriptions,
        &own_accounts(conn)?,
        now,
        skipped,
    )
}

/// The rules' changes with the own accounts as they will be after the op that carries them.
pub fn changes_with_own(conn: &Connection, own: &[OwnAccount], now: i64) -> AppResult<Vec<Change>> {
    let rules = store::rules(conn)?;
    changes_stored(conn, &rules, &Matchers::load(conn)?, own, now, None)
}

/// The changes that bring `lines` in line with `claims`, the invoices' claims as a document op leaves them, and
/// with the rules and subscriptions.
pub fn settle(
    conn: &Connection,
    claims: &HashMap<String, DecisionRow>,
    lines: &HashSet<String>,
    now: i64,
) -> AppResult<Vec<Change>> {
    let rules = store::rules(conn)?;
    let deciding = Deciding {
        rules: &rules,
        subscriptions: &Matchers::load(conn)?,
        own: &own_accounts(conn)?,
        claims,
    };
    changes_for(conn, &deciding, now, |line| lines.contains(&line.id))
}

struct Deciding<'a> {
    rules: &'a [RuleRow],
    subscriptions: &'a Matchers,
    own: &'a [OwnAccount],
    claims: &'a HashMap<String, DecisionRow>,
}

fn changes_stored(
    conn: &Connection,
    rules: &[RuleRow],
    subscriptions: &Matchers,
    own: &[OwnAccount],
    now: i64,
    skipped: Option<&str>,
) -> AppResult<Vec<Change>> {
    let claims = links::stored_claims(conn, now)?;
    let deciding = Deciding {
        rules,
        subscriptions,
        own,
        claims: &claims,
    };
    changes_for(conn, &deciding, now, |line| {
        skipped != Some(line.id.as_str())
    })
}

/// The owner's decisions stay; every other line takes `wanted`.
fn changes_for(
    conn: &Connection,
    deciding: &Deciding,
    now: i64,
    in_scope: impl Fn(&TransactionRow) -> bool,
) -> AppResult<Vec<Change>> {
    let existing = store::decisions(conn)?;
    let lines = statements::all_transactions(conn)?;
    let closed = taxyears::closed_years(conn)?;
    let ruled: HashMap<&str, DecisionRow> = lines
        .iter()
        .filter_map(|l| {
            engine::decide(deciding.rules, l, deciding.own, now).map(|d| (l.id.as_str(), d))
        })
        .collect();
    let recomputed = |line: &TransactionRow| {
        !existing.get(&line.id).is_some_and(DecisionRow::by_owner)
            && in_scope(line)
            && !taxyears::in_closed(&closed, &line.value_date)
    };
    let kept = lines
        .iter()
        .filter(|l| !recomputed(l))
        .filter_map(|l| existing.get(&l.id));
    let charges = deciding
        .subscriptions
        .assign(&lines, &matcher::taken(kept), |line| {
            recomputed(line) && !ruled.contains_key(line.id.as_str())
        });
    let mut changes = Vec::new();
    for line in &lines {
        let ruled = ruled.get(line.id.as_str());
        if taxyears::in_closed(&closed, &line.value_date) {
            if in_scope(line) && !existing.contains_key(&line.id) {
                changes.extend(closed_year_ignore(ruled.cloned())?);
            }
            continue;
        }
        if !recomputed(line) {
            continue;
        }
        let charge = charges.decide(line, now);
        let wanted = wanted(ruled, charge, deciding.claims.get(&line.id));
        if let Some(change) = change_for(existing.get(&line.id), wanted)? {
            changes.push(change);
        }
    }
    Ok(changes)
}

/// A rule's subscription, then the subscription's own match (an invoice is its evidence), then the linked
/// invoice's claim, then any other rule.
fn wanted(
    ruled: Option<&DecisionRow>,
    charge: Option<DecisionRow>,
    claim: Option<&DecisionRow>,
) -> Option<DecisionRow> {
    ruled
        .filter(|r| r.kind == Action::Subscription)
        .cloned()
        .or(charge)
        .or_else(|| claim.cloned())
        .or_else(|| ruled.cloned())
}

/// A closed year takes only decisions that count nowhere, so an undecided line the rules ignore leaves Review.
pub fn closed_year_ignore(ruled: Option<DecisionRow>) -> AppResult<Option<Change>> {
    ruled
        .filter(|r| r.kind == Action::Ignore)
        .map(|r| Change::insert(store::DECISIONS, &r))
        .transpose()
}

fn change_for(
    current: Option<&DecisionRow>,
    wanted: Option<DecisionRow>,
) -> AppResult<Option<Change>> {
    Ok(match (current, wanted) {
        (None, None) => None,
        (None, Some(new)) => Some(Change::insert(store::DECISIONS, &new)?),
        (Some(old), None) => Some(Change::delete(store::DECISIONS, old)?),
        (Some(old), Some(new)) if old.same_as(&new) => None,
        (Some(old), Some(new)) => Some(Change::update(store::DECISIONS, old, &new)?),
    })
}

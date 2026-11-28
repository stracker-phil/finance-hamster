//! Review: the lines neither a rule nor the owner decided, one at a time. A hand decision can also become a
//! rule for the line's merchant token, which then decides the other lines it matches.

mod actions;
pub mod commands;
pub mod details;
mod scope;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use crate::accounts;
use crate::date::{self, DateOrder};
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::money::{Money, format_money, format_plain, format_signed};
use crate::rules::store::{self as rules_store, Action, DecisionRow};
use crate::rules::{self, ItemOption};
use crate::settings::NumberFormat;
use crate::statements::store::{self as statements, TransactionRow};
use crate::subscriptions::{
    self,
    matcher::{self, Assignment, Matchers, charged_in},
};
use crate::taxyears::TrackedFrom;
use crate::tr;
use actions::{
    ActionOption, action_options, checked_item_key, checked_subscription, label, makes_rule,
};
pub use scope::{ReviewAccount, Scope};

/// A line waiting for a decision, as the Review card shows it.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ReviewLine {
    pub id: String,
    pub account_name: String,
    /// The account tile's letter and color, by the account's place in the account list.
    pub account_letter: String,
    pub account_tone: i64,
    /// `Tue, 10 Nov 2026`.
    pub date: String,
    pub title: String,
    pub amount: String,
    /// The booking text and its detail lines as printed.
    pub raw: String,
    /// The merchant token an "Always do this" rule matches, e.g. `SEITENWEISE`.
    pub key: String,
    /// What the owner decided for this key before.
    pub suggestion: Option<Action>,
    /// The item to assign if ANV: the one last used for this key.
    pub item_key: Option<String>,
    /// `last used for Buchhandlung Seitenweise`.
    pub item_why: Option<String>,
    /// A subscription's bank text at another amount than its plan's.
    pub plan_changed: Option<PlanChanged>,
}

/// What the "Plan changed?" card offers: the subscription and the line's amount for its new plan.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PlanChanged {
    pub subscription_id: String,
    pub name: String,
    /// `Lumen AI usually charges USD 24.00; this charge is USD 120.00.`
    pub text: String,
    /// The charge in the plan's currency as typed in a sheet, `120.00`.
    pub amount: String,
    pub currency: String,
    /// The line's date, `YYYY-MM-DD`, where a new plan would start.
    pub date: String,
}

/// An active subscription a line can be linked to.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SubscriptionOption {
    pub id: String,
    pub name: String,
    pub letter: String,
    pub tone: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ReviewQueue {
    /// Newest first; only those of the scope: the chosen account's, those the Account page's filter kept.
    pub lines: Vec<ReviewLine>,
    /// The accounts with waiting lines, in the account list's order, and the chosen one even when it has none.
    pub accounts: Vec<ReviewAccount>,
    /// Waiting lines outside the scope.
    pub elsewhere: u32,
    pub items: Vec<ItemOption>,
    pub subscriptions: Vec<SubscriptionOption>,
    /// ANV, Subscription and Ignore.
    pub actions: Vec<ActionOption>,
}

/// The merchant, the counterparty or the booking text.
pub fn title_of(t: &TransactionRow) -> String {
    t.merchant
        .clone()
        .or_else(|| t.counterparty.clone())
        .unwrap_or_else(|| t.text.clone())
}

/// The significant token of a title: its first word, or the first two when the first is short.
pub fn key_of(title: &str) -> String {
    let words: Vec<String> = title
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphabetic))
        .map(str::to_uppercase)
        .collect();
    match words.as_slice() {
        [] => title.trim().to_uppercase(),
        [first, second, ..] if first.chars().count() < 4 => format!("{first} {second}"),
        [first, ..] => first.clone(),
    }
}

/// The waiting lines per account, without those before the first tax year.
pub fn undecided_by_account(conn: &Connection) -> AppResult<HashMap<String, u32>> {
    let tracked = TrackedFrom::load(conn)?;
    let mut query = conn.prepare(&format!(
        "SELECT t.account_id, COUNT(*) FROM {} t LEFT JOIN {} d ON d.id = t.id \
         WHERE d.id IS NULL AND (?1 IS NULL OR t.value_date >= ?1) GROUP BY t.account_id",
        statements::TRANSACTIONS,
        rules_store::DECISIONS
    ))?;
    let rows = query.query_map([tracked.day()], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// An account's tile tone, by its place in the account list, and its name.
pub(super) fn account_tile(accounts: &[accounts::AccountRow], id: &str) -> (i64, String) {
    accounts
        .iter()
        .enumerate()
        .find(|(_, a)| a.id == id)
        .map(|(i, a)| (crate::tile::tone(i), a.name.clone()))
        .unwrap_or_default()
}

pub(super) fn raw_text(t: &TransactionRow) -> String {
    let extra: Vec<String> = serde_json::from_str(&t.extra).unwrap_or_default();
    std::iter::once(t.text.clone())
        .chain(extra)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The newest hand decision for one key.
struct Earlier {
    action: Action,
    item_key: Option<String>,
    /// The title of the line it was made for.
    title: String,
}

/// The waiting lines from the first tax year on, those of `scope` in `lines`.
pub fn queue(
    db: &Db,
    format: NumberFormat,
    order: DateOrder,
    scope: &Scope,
) -> AppResult<ReviewQueue> {
    let tracked = db.read(TrackedFrom::load)?;
    let lines = db.read(statements::all_transactions)?;
    let decisions = db.read(rules_store::decisions)?;
    let accounts = db.read(accounts::rows)?;
    let matchers = db.read(Matchers::load)?;
    let asked = matchers.assign(&lines, &matcher::taken(decisions.values()), |t| {
        !decisions.contains_key(&t.id)
    });
    let mut earlier: HashMap<String, Earlier> = HashMap::new();
    for line in &lines {
        if let Some(d) = decisions.get(&line.id).filter(|d| d.by_owner()) {
            let title = title_of(line);
            earlier.insert(
                key_of(&title),
                Earlier {
                    action: d.kind,
                    item_key: d.item_key.clone(),
                    title,
                },
            );
        }
    }
    let undecided: Vec<&TransactionRow> = lines
        .iter()
        .filter(|t| !decisions.contains_key(&t.id) && tracked.keeps(&t.value_date))
        .collect();
    let elsewhere = undecided.iter().filter(|t| !scope.keeps(t)).count() as u32;
    let review_accounts =
        scope::accounts_with_waiting(&accounts, &undecided, scope.account.as_deref());
    let mut waiting: Vec<ReviewLine> = undecided
        .into_iter()
        .filter(|t| scope.keeps(t))
        .map(|t| {
            let title = title_of(t);
            let key = key_of(&title);
            let before = earlier.get(&key);
            let (account_tone, account_name) = account_tile(&accounts, &t.account_id);
            ReviewLine {
                id: t.id.clone(),
                account_letter: crate::tile::letter(&account_name),
                account_name,
                account_tone,
                date: date::parse(&t.value_date)
                    .map(|d| date::weekday_short_year(d, order))
                    .unwrap_or_default(),
                amount: format_signed(&Money::eur(t.cents), format),
                raw: raw_text(t),
                suggestion: before.map(|b| b.action),
                item_key: before.and_then(|b| b.item_key.clone()),
                item_why: before.filter(|b| b.item_key.is_some()).map(|b| {
                    let title = &b.title;
                    tr!("last used for {title}", "zuletzt verwendet für {title}")
                }),
                plan_changed: plan_changed(&asked, t, format),
                title,
                key,
            }
        })
        .collect();
    waiting.reverse();
    Ok(ReviewQueue {
        lines: waiting,
        accounts: review_accounts,
        elsewhere,
        items: rules::items(db)?,
        subscriptions: subscription_options(db)?,
        actions: action_options(),
    })
}

fn plan_changed(
    asked: &Assignment,
    t: &TransactionRow,
    format: NumberFormat,
) -> Option<PlanChanged> {
    let (sub, plan) = asked.asks_about(&t.id)?;
    let money = |cents| {
        format_money(
            &Money {
                cents,
                currency: plan.currency.clone(),
            },
            format,
        )
    };
    let charged = charged_in(t, &plan.currency);
    let text = match charged {
        Some(cents) => tr!(
            "{} usually charges {}; this charge is {}.",
            "{} bucht normalerweise {} ab; diese Abbuchung ist {}.",
            sub.name,
            money(plan.cents),
            money(cents)
        ),
        None => tr!(
            "{} usually charges {}.",
            "{} bucht normalerweise {} ab.",
            sub.name,
            money(plan.cents)
        ),
    };
    Some(PlanChanged {
        subscription_id: sub.id.clone(),
        name: sub.name.clone(),
        text,
        amount: format_plain(charged.unwrap_or(plan.cents), format),
        currency: plan.currency.clone(),
        date: t.value_date.clone(),
    })
}

fn subscription_options(db: &Db) -> AppResult<Vec<SubscriptionOption>> {
    Ok(db
        .read(subscriptions::store::subscriptions)?
        .into_iter()
        .filter(|s| s.ended_on.is_none())
        .map(|s| SubscriptionOption {
            letter: crate::tile::letter(&s.name),
            id: s.id,
            name: s.name,
            tone: s.tone,
        })
        .collect())
}

/// Decides a line by hand; with `always`, also adds a rule for its key and applies it to the other lines.
#[allow(clippy::too_many_arguments)]
pub fn decide(
    db: &Db,
    line_id: &str,
    action: Action,
    item_key: Option<String>,
    subscription_id: Option<String>,
    always: bool,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    decide_as(
        db,
        line_id,
        action,
        item_key,
        subscription_id,
        always,
        None,
        now,
        source,
    )
}

/// The shortest text a rule may match on; shorter terms match too much by accident.
const MIN_TERM: usize = 3;

/// The text an "Always" rule matches: the owner's `term`, which must appear in the line, or the title's key.
pub fn rule_term(line: &TransactionRow, term: Option<&str>) -> AppResult<String> {
    let Some(term) = term.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")) else {
        return Ok(key_of(&title_of(line)));
    };
    let term = term.to_uppercase();
    if term.chars().count() < MIN_TERM {
        return Err(AppError::InvalidField {
            field: "review.term".into(),
            message: tr!(
                "Select at least {MIN_TERM} characters",
                "Markiere mindestens {MIN_TERM} Zeichen"
            ),
        });
    }
    if !crate::rules::engine::line_text(line).contains(&term) {
        return Err(AppError::InvalidField {
            field: "review.term".into(),
            message: tr!(
                "“{term}” isn't in this line",
                "„{term}“ steht nicht in dieser Buchung"
            ),
        });
    }
    Ok(term)
}

/// `decide` with the text the rule matches on: `term` (from the line's text), else the title's key. A
/// subscription finds its charges by its own bank text, so a Subscription decision makes no rule.
#[allow(clippy::too_many_arguments)]
pub fn decide_as(
    db: &Db,
    line_id: &str,
    action: Action,
    item_key: Option<String>,
    subscription_id: Option<String>,
    always: bool,
    term: Option<&str>,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let line = db
        .read(|c| statements::transaction_by_id(c, line_id))?
        .ok_or_else(|| AppError::NotFound(tr!("No line {line_id}", "Keine Buchung {line_id}")))?;
    let item_key = checked_item_key(db, action, item_key)?;
    let subscription_id = checked_subscription(db, action, subscription_id)?;
    let always = always && makes_rule(action);
    let term = if always {
        Some(rule_term(&line, term)?)
    } else {
        None
    };
    // Deciding a line again (a change from the Account page) replaces the earlier decision.
    let before = db.read(rules_store::decisions)?.remove(&line.id);
    let decision = DecisionRow {
        id: line.id.clone(),
        kind: action,
        item_key: item_key.clone(),
        subscription_id,
        document_id: None,
        rule_id: None,
        decided_at: now,
    };
    let title = title_of(&line);
    let mut changes = vec![match &before {
        Some(before) => Change::update(rules_store::DECISIONS, before, &decision)?,
        None => Change::insert(rules_store::DECISIONS, &decision)?,
    }];
    let mut label = format!("{}: {title}", label(action));
    if let Some(term) = term {
        let mut all = db.read(rules_store::rules)?;
        let rule = rules::appended(&all, &term, action, item_key, now);
        changes.push(Change::insert(rules_store::RULES, &rule)?);
        all.push(rule);
        changes.extend(db.read(|c| rules::apply::changes_except(c, &all, now, Some(&line.id)))?);
        label.push_str(&tr!(" · rule created", " · Regel erstellt"));
    }
    db.write(Op::new(label, changes), source)
}

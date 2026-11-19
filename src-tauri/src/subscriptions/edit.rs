//! Writing subscriptions: New and Edit share one form; Change Plan ends the current plan the day before the new
//! one starts, so charges stay with the plan whose period they fall in. Every write re-matches the lines
//! against the subscriptions as they will be, in the same op.

use std::collections::HashMap;

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::matcher::Matchers;
use super::store::{self, Interval, PlanRow, Reminder, SubscriptionRow};
use crate::date;
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::money::parse_cents;
use crate::rules::{self, apply, store as rules_store};
use crate::tr;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SubscriptionForm {
    pub name: String,
    pub tone: i64,
    pub category: String,
    pub active: bool,
    /// The last day it runs, when not active; today when left empty.
    pub ended_on: Option<String>,
    pub amount: String,
    pub currency: String,
    pub interval: Interval,
    /// The first charge of a new subscription; ignored when editing.
    pub start: String,
    pub reminder: Reminder,
    pub item_key: Option<String>,
    pub match_text: String,
    /// Only the plan's exact amount is this subscription; otherwise another amount asks in Review.
    pub exact_only: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct PlanForm {
    /// Empty keeps the current plan's name.
    pub name: String,
    pub amount: String,
    pub currency: String,
    pub interval: Interval,
    pub start: String,
}

fn invalid(field: &str, message: String) -> AppError {
    AppError::InvalidField {
        field: format!("subscription.{field}"),
        message,
    }
}

fn amount(text: &str) -> AppResult<i64> {
    parse_cents(text)
        .map(i64::abs)
        .filter(|c| *c > 0)
        .ok_or_else(|| invalid("amount", tr!("This isn't an amount", "Das ist kein Betrag")))
}

fn currency(text: &str) -> AppResult<String> {
    let code = text.trim().to_uppercase();
    if code.len() == 3 && code.chars().all(|c| c.is_ascii_alphabetic()) {
        Ok(code)
    } else {
        Err(invalid(
            "currency",
            tr!(
                "A three-letter code, such as EUR",
                "Ein dreistelliger Code, etwa EUR"
            ),
        ))
    }
}

fn day(field: &str, text: &str) -> AppResult<NaiveDate> {
    date::parse(text).ok_or_else(|| invalid(field, tr!("This isn't a date", "Das ist kein Datum")))
}

/// The first plan's name, the same in both languages.
fn standard() -> String {
    "Standard".into()
}

/// The subscription row a form describes, keeping `id` and `created_at`.
fn row_of(
    db: &Db,
    form: &SubscriptionForm,
    id: String,
    created_at: i64,
    today: NaiveDate,
) -> AppResult<SubscriptionRow> {
    let name = form.name.trim();
    if name.is_empty() {
        return Err(invalid(
            "name",
            tr!("Give it a name", "Gib ihm einen Namen"),
        ));
    }
    if form.match_text.trim().is_empty() {
        return Err(invalid(
            "match",
            tr!(
                "The bank text its charges contain",
                "Der Banktext, den seine Abbuchungen enthalten"
            ),
        ));
    }
    if let Some(key) = &form.item_key
        && !rules::items(db)?.iter().any(|i| &i.key == key)
    {
        return Err(invalid(
            "item",
            tr!(
                "Choose one of the year's items",
                "Wähle einen Posten des Jahres"
            ),
        ));
    }
    let ended_on = if form.active {
        None
    } else {
        Some(match form.ended_on.as_deref().map(str::trim) {
            Some(text) if !text.is_empty() => date::iso(day("endedOn", text)?),
            _ => date::iso(today),
        })
    };
    Ok(SubscriptionRow {
        id,
        name: name.to_string(),
        tone: form.tone.rem_euclid(crate::tile::TONES),
        category: form.category.trim().to_string(),
        ended_on,
        reminder: form.reminder,
        item_key: form.item_key.clone(),
        match_text: form.match_text.trim().to_string(),
        exact_only: form.exact_only,
        created_at,
    })
}

/// Writes `changes` with the decisions they bring: the lines matched against `subscriptions` and `plans` as
/// they will be.
fn write_matched(
    db: &Db,
    label: String,
    mut changes: Vec<Change>,
    subscriptions: Vec<SubscriptionRow>,
    plans: Vec<PlanRow>,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let matchers = Matchers::new(subscriptions, plans);
    changes.extend(db.read(|c| {
        let rules = rules_store::rules(c)?;
        apply::changes_with(c, &rules, &matchers, now, None)
    })?);
    db.write(Op::new(label, changes), source)
}

fn current_state(db: &Db) -> AppResult<(Vec<SubscriptionRow>, Vec<PlanRow>)> {
    db.read(|c| Ok((store::subscriptions(c)?, store::plans(c)?)))
}

fn existing(subscriptions: &[SubscriptionRow], id: &str) -> AppResult<SubscriptionRow> {
    subscriptions
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .ok_or_else(|| AppError::NotFound(tr!("No subscription {id}", "Kein Abo {id}")))
}

fn replace(rows: &mut [SubscriptionRow], row: &SubscriptionRow) {
    if let Some(slot) = rows.iter_mut().find(|r| r.id == row.id) {
        *slot = row.clone();
    }
}

/// Adds a subscription with its first plan.
pub fn create(
    db: &Db,
    form: &SubscriptionForm,
    today: NaiveDate,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let sub = row_of(db, form, uuid::Uuid::new_v4().to_string(), now, today)?;
    let plan = PlanRow {
        id: uuid::Uuid::new_v4().to_string(),
        subscription_id: sub.id.clone(),
        name: standard(),
        cents: amount(&form.amount)?,
        currency: currency(&form.currency)?,
        interval: form.interval,
        start: date::iso(day("start", &form.start)?),
        end: None,
        created_at: now,
    };
    let (mut subscriptions, mut plans) = current_state(db)?;
    let changes = vec![
        Change::insert(store::SUBSCRIPTIONS, &sub)?,
        Change::insert(store::PLANS, &plan)?,
    ];
    let name = &sub.name;
    let label = tr!("New Subscription: {name}", "Neues Abo: {name}");
    subscriptions.push(sub);
    plans.push(plan);
    write_matched(db, label, changes, subscriptions, plans, now, source)
}

/// Fixes a subscription and its current plan in place, without plan history.
pub fn update(
    db: &Db,
    id: &str,
    form: &SubscriptionForm,
    today: NaiveDate,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let (mut subscriptions, mut plans) = current_state(db)?;
    let before = existing(&subscriptions, id)?;
    let after = row_of(db, form, before.id.clone(), before.created_at, today)?;
    let mut changes = vec![Change::update(store::SUBSCRIPTIONS, &before, &after)?];
    if let Some(plan) = plans.iter_mut().rev().find(|p| p.subscription_id == id) {
        let fixed = PlanRow {
            cents: amount(&form.amount)?,
            currency: currency(&form.currency)?,
            interval: form.interval,
            ..plan.clone()
        };
        if fixed != *plan {
            changes.push(Change::update(store::PLANS, plan, &fixed)?);
            *plan = fixed;
        }
    }
    replace(&mut subscriptions, &after);
    let name = &after.name;
    let label = tr!("Edit Subscription: {name}", "Abo bearbeiten: {name}");
    write_matched(db, label, changes, subscriptions, plans, now, source)
}

/// Ends the current plan the day before `form.start` and starts the new one.
pub fn change_plan(
    db: &Db,
    id: &str,
    form: &PlanForm,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let (subscriptions, mut plans) = current_state(db)?;
    let sub = existing(&subscriptions, id)?;
    let start = day("start", &form.start)?;
    let mut changes = Vec::new();
    // Without a name, a price change keeps the current plan's.
    let name = match form.name.trim() {
        "" => plans
            .iter()
            .rev()
            .find(|p| p.subscription_id == id)
            .map_or_else(standard, |p| p.name.clone()),
        typed => typed.to_string(),
    };
    if let Some(current) = plans.iter_mut().rev().find(|p| p.subscription_id == id) {
        if date::iso(start) <= current.start {
            return Err(invalid(
                "start",
                tr!(
                    "After the current plan's start",
                    "Nach dem Beginn des aktuellen Tarifs"
                ),
            ));
        }
        let ended = PlanRow {
            end: start.checked_sub_days(Days::new(1)).map(date::iso),
            ..current.clone()
        };
        changes.push(Change::update(store::PLANS, current, &ended)?);
        *current = ended;
    }
    let plan = PlanRow {
        id: uuid::Uuid::new_v4().to_string(),
        subscription_id: id.to_string(),
        name,
        cents: amount(&form.amount)?,
        currency: currency(&form.currency)?,
        interval: form.interval,
        start: date::iso(start),
        end: None,
        created_at: now,
    };
    changes.push(Change::insert(store::PLANS, &plan)?);
    plans.push(plan);
    let name = &sub.name;
    let label = tr!("Change Plan: {name}", "Tarif ändern: {name}");
    write_matched(db, label, changes, subscriptions, plans, now, source)
}

/// Ends a subscription on `ended_on` (None: resumes it); nothing is deleted.
pub fn set_ended(
    db: &Db,
    id: &str,
    ended_on: Option<&str>,
    now: i64,
    source: Source,
) -> AppResult<Written> {
    let (mut subscriptions, plans) = current_state(db)?;
    let before = existing(&subscriptions, id)?;
    let after = SubscriptionRow {
        ended_on: ended_on
            .map(|text| day("endedOn", text).map(date::iso))
            .transpose()?,
        ..before.clone()
    };
    let label = match ended_on {
        Some(_) => tr!("End Subscription: {}", "Abo beenden: {}", before.name),
        None => tr!("Resume Subscription: {}", "Abo fortsetzen: {}", before.name),
    };
    let changes = vec![Change::update(store::SUBSCRIPTIONS, &before, &after)?];
    replace(&mut subscriptions, &after);
    write_matched(db, label, changes, subscriptions, plans, now, source)
}

/// A closed year keeps what its charges count, so a subscription with an item can only end there.
fn refuse_closed_charges(
    db: &Db,
    id: &str,
    decisions: &HashMap<String, rules_store::DecisionRow>,
) -> AppResult<()> {
    let closed = db.read(crate::taxyears::closed_years)?;
    let year = db
        .read(crate::statements::store::all_transactions)?
        .into_iter()
        .filter(|t| {
            decisions
                .get(&t.id)
                .is_some_and(|d| d.subscription_id.as_deref() == Some(id))
        })
        .filter_map(|t| t.value_date.get(..4)?.parse::<i32>().ok())
        .find(|year| closed.contains(year));
    match year {
        Some(year) => Err(AppError::InvalidInput(tr!(
            "It has charges in the closed tax year {year}; end it instead",
            "Es hat Abbuchungen im abgeschlossenen Steuerjahr {year}; beende es stattdessen"
        ))),
        None => Ok(()),
    }
}

/// Deletes a subscription and its plans; its charges go back to Review.
pub fn delete(db: &Db, id: &str, now: i64, source: Source) -> AppResult<Written> {
    let (mut subscriptions, mut plans) = current_state(db)?;
    let sub = existing(&subscriptions, id)?;
    let decisions = db.read(rules_store::decisions)?;
    if sub.item_key.is_some() {
        refuse_closed_charges(db, id, &decisions)?;
    }
    // Its decisions go first, while the subscription still says whether they counted (db/frozen.rs).
    let mut changes = Vec::new();
    for decision in decisions.values() {
        if decision.by_hand() && decision.subscription_id.as_deref() == Some(id) {
            changes.push(Change::delete(rules_store::DECISIONS, decision)?);
        }
    }
    for plan in plans.iter().filter(|p| p.subscription_id == id) {
        changes.push(Change::delete(store::PLANS, plan)?);
    }
    changes.push(Change::delete(store::SUBSCRIPTIONS, &sub)?);
    subscriptions.retain(|s| s.id != id);
    plans.retain(|p| p.subscription_id != id);
    let name = &sub.name;
    let label = tr!("Delete Subscription: {name}", "Abo löschen: {name}");
    write_matched(db, label, changes, subscriptions, plans, now, source)
}

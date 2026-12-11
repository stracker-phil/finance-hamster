//! The Reload checks of ADR 0040: keys that are unique and still there, and references that resolve.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;

use super::check::date;
use super::model::Ruleset;
use super::model::items::{EstimateRule, ItemKind};
use super::model::questions::QuestionType;
use super::model::rates::Vehicle;

fn missing_question(at: &str, question: &str) -> String {
    crate::tr!(
        "{at}: the question \"{question}\" doesn't exist",
        "{at}: Die Frage „{question}“ gibt es nicht"
    )
}

pub(super) fn reload_checks(r: &Ruleset, used_keys: &BTreeSet<String>, p: &mut Vec<String>) {
    let mut keys = BTreeSet::new();
    for item in &r.items {
        if !keys.insert(item.key.as_str()) {
            p.push(crate::tr!(
                "items: the key \"{}\" is used twice",
                "items: Der Schlüssel „{}“ kommt zweimal vor",
                item.key
            ));
        }
    }
    for key in used_keys {
        if !keys.contains(key.as_str()) {
            p.push(crate::tr!(
                "items: \"{key}\" is missing, but entries use it; keys can't be removed or renamed",
                "items: „{key}“ fehlt, wird aber von Einträgen verwendet; Schlüssel können nicht entfernt oder umbenannt werden"
            ));
        }
    }
    let sections: BTreeSet<&str> = r.sections.iter().map(|s| s.id.as_str()).collect();
    let questions: BTreeMap<&str, QuestionType> = r
        .questions
        .iter()
        .map(|q| (q.id.as_str(), q.kind))
        .collect();
    for (i, item) in r.items.iter().enumerate() {
        let at = format!("items[{i}] ({})", item.key);
        if !sections.contains(item.section.as_str()) {
            p.push(crate::tr!(
                "{at}: the section \"{}\" doesn't exist",
                "{at}: Den Abschnitt „{}“ gibt es nicht",
                item.section
            ));
        }
        if let Some(d) = &item.depreciation
            && !r.useful_life.contains_key(&d.asset_class)
        {
            p.push(crate::tr!(
                "{at}: the asset class \"{}\" has no usefulLife",
                "{at}: Die Anlagenklasse „{}“ hat kein usefulLife",
                d.asset_class
            ));
        }
        for rule in &item.estimate {
            match rule {
                EstimateRule::Requires { question, .. }
                    if !questions.contains_key(question.as_str()) =>
                {
                    p.push(missing_question(&at, question));
                }
                EstimateRule::ReduceBy { question } => match questions.get(question.as_str()) {
                    None => p.push(missing_question(&at, question)),
                    Some(QuestionType::Integer) => p.push(crate::tr!(
                        "{at}: reduceBy needs an amount question, \"{question}\" is an integer",
                        "{at}: reduceBy braucht eine Betragsfrage, „{question}“ ist eine ganze Zahl"
                    )),
                    Some(QuestionType::Amount) => {}
                },
                EstimateRule::ReduceByPerUnit { question, .. } => {
                    match questions.get(question.as_str()) {
                        None => p.push(missing_question(&at, question)),
                        Some(QuestionType::Amount) => p.push(crate::tr!(
                            "{at}: reduceByPerUnit needs an integer question, \"{question}\" is an amount",
                            "{at}: reduceByPerUnit braucht eine Ganzzahlfrage, „{question}“ ist ein Betrag"
                        )),
                        Some(QuestionType::Integer) => {}
                    }
                }
                EstimateRule::Requires { .. } | EstimateRule::Cap { .. } => {}
            }
        }
        if item.kind == ItemKind::Trips
            && let Some(vehicle) = item.vehicle
            && !r
                .rates
                .kilometergeld
                .iter()
                .any(|rate| rate.vehicle == vehicle)
        {
            p.push(crate::tr!(
                "{at}: there is no kilometergeld rate for the vehicle \"{}\"",
                "{at}: Für das Fahrzeug „{}“ gibt es keinen kilometergeld-Satz",
                vehicle.as_str()
            ));
        }
    }
    km_ranges(r, p);
}

/// Each vehicle's ranges must lie inside the year and not overlap.
fn km_ranges(r: &Ruleset, p: &mut Vec<String>) {
    let first = NaiveDate::from_ymd_opt(r.year, 1, 1);
    let last = NaiveDate::from_ymd_opt(r.year, 12, 31);
    let mut by_vehicle: BTreeMap<Vehicle, Vec<(NaiveDate, NaiveDate, usize)>> = BTreeMap::new();
    for (i, rate) in r.rates.kilometergeld.iter().enumerate() {
        let (Some(from), Some(to)) = (date(&rate.from), date(&rate.to)) else {
            continue;
        };
        let at = format!("rates.kilometergeld[{i}]");
        if from > to {
            p.push(crate::tr!(
                "{at}: from is after to",
                "{at}: from liegt nach to"
            ));
        }
        if Some(from) < first || Some(to) > last {
            p.push(crate::tr!(
                "{at}: the range falls outside {}",
                "{at}: Der Zeitraum liegt außerhalb von {}",
                r.year
            ));
        }
        by_vehicle
            .entry(rate.vehicle)
            .or_default()
            .push((from, to, i));
    }
    for ranges in by_vehicle.values_mut() {
        ranges.sort();
        for pair in ranges.windows(2) {
            let ((_, end, a), (start, _, b)) = (pair[0], pair[1]);
            if start <= end {
                p.push(crate::tr!(
                    "rates.kilometergeld[{a}] and [{b}]: the ranges overlap",
                    "rates.kilometergeld[{a}] und [{b}]: Die Zeiträume überschneiden sich"
                ));
            }
        }
    }
}

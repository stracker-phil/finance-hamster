//! The Depreciation block of the Document page: the yearly slices of a purchase above the GWG limit, in words.

use serde::Serialize;
use ts_rs::TS;

use super::amounts;
use super::depreciation::{self, Schedule};
use super::store::DocumentRow;
use crate::date::DateOrder;
use crate::db::Db;
use crate::error::AppResult;
use crate::money::{Money, format_money};
use crate::rules;
use crate::settings::NumberFormat;
use crate::{tr, tr_plural};

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct SliceView {
    pub year: i32,
    pub amount: String,
    /// `half year`, `frozen`.
    pub note: Option<String>,
    /// The slice's year is closed, so it can no longer change.
    pub frozen: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct DepreciationView {
    /// What is spread: the counted amount, `€1,500.00`.
    pub cost: String,
    pub years: u32,
    /// The years the rules give, shown beside the choice: `The rules give computers 3 years`.
    pub rule: String,
    /// Changed from the rule's years for this document.
    pub own: bool,
    /// Why it is spread, in words.
    pub why: String,
    pub slices: Vec<SliceView>,
}

/// The Depreciation block of a document whose counted amount is spread over several years.
pub(super) fn depreciation_view(
    db: &Db,
    doc: &DocumentRow,
    paid: Option<i64>,
    format: NumberFormat,
) -> AppResult<Option<DepreciationView>> {
    let (Some(paid), Some(day), Some(key)) = (
        paid,
        doc.pay_date.as_deref().and_then(crate::date::parse),
        doc.item_key.as_ref(),
    ) else {
        return Ok(None);
    };
    let year = chrono::Datelike::year(&day);
    let Some(ruleset) = rules::ruleset_for_year(db, year)? else {
        return Ok(None);
    };
    let Some(item) = ruleset.items.iter().find(|i| &i.key == key) else {
        return Ok(None);
    };
    let cost = amounts::anv_cents(paid, doc.work_share);
    let schedule = depreciation::schedule(cost, day, item, &ruleset, doc.useful_life);
    let Schedule::Spread {
        asset_class,
        rule_years,
        years,
        half_year,
        slices,
    } = schedule
    else {
        return Ok(None);
    };
    let eur = |c: i64| format_money(&Money::eur(c), format);
    let closed: Vec<i32> = db
        .read(crate::taxyears::rows)?
        .into_iter()
        .filter(|y| y.state == crate::taxyears::YearState::Closed)
        .map(|y| y.year)
        .collect();
    let (cost_text, limit) = (eur(cost), eur(ruleset.settings.gwg_limit.0));
    let mut why = tr_plural!(
        years,
        "{cost_text} is more than {limit}, so it counts over {years} year",
        "{cost_text} is more than {limit}, so it counts over {years} years",
        "{cost_text} ist mehr als {limit} und zählt daher über {years} Jahr",
        "{cost_text} ist mehr als {limit} und zählt daher über {years} Jahre"
    );
    if half_year {
        let setting = &ruleset.settings.half_year_from;
        let from = crate::date::parse(&format!("{year}-{setting}")).map_or_else(
            || setting.clone(),
            |d| crate::date::day_month(d, DateOrder::system()),
        );
        why.push_str(&tr!(
            "; bought from {from} on, the first and the last year count half",
            "; ab {from} gekauft, zählen das erste und das letzte Jahr halb"
        ));
    }
    why.push('.');
    Ok(Some(DepreciationView {
        cost: eur(cost),
        years,
        rule: {
            let class = crate::taxrules::view::asset_class(&asset_class);
            tr!(
                "The rules give {class} {rule_years} years",
                "Die Regeln geben {class} {rule_years} Jahre"
            )
        },
        own: doc.useful_life.is_some_and(|y| y != rule_years),
        why,
        slices: slices
            .iter()
            .map(|s| SliceView {
                year: s.year,
                amount: eur(s.cents),
                note: if closed.contains(&s.year) {
                    Some(tr!("frozen", "eingefroren"))
                } else if s.half {
                    Some(tr!("half year", "halbes Jahr"))
                } else {
                    None
                },
                frozen: closed.contains(&s.year),
            })
            .collect(),
    }))
}

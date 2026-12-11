//! The parts of the tax year page computed from the gathered facts: questions, progress, Kennzahlen, months
//! and the Werbungskostenpauschale note.

use std::collections::{BTreeMap, HashMap};

use chrono::Datelike;

use super::entries;
use super::facts::{Facts, Placed, eur, is_countable};
use super::notes;
use super::page::{AddKind, KennzahlView, MonthView, QuestionView, YearRow};
use super::payments::Payment;
use crate::date;
use crate::money::{copy_value, format_plain};
use crate::payslips::HomeOffice;
use crate::settings::NumberFormat;
use crate::taxrules::model::Ruleset;
use crate::taxrules::model::items::{Item, ItemKind};
use crate::taxrules::model::questions::QuestionType;

pub fn question_views(
    ruleset: &Ruleset,
    given: &HashMap<String, i64>,
    format: NumberFormat,
) -> Vec<QuestionView> {
    ruleset
        .questions
        .iter()
        .map(|q| {
            let value = given.get(&q.id).map(|v| match q.kind {
                QuestionType::Integer => v.to_string(),
                QuestionType::Amount => format_plain(*v, format),
            });
            QuestionView {
                id: q.id.clone(),
                label: q.display_label().to_string(),
                help: q.display_help().map(str::to_string),
                unit: q.display_unit().map(str::to_string),
                answered: value.is_some(),
                source: None,
                read_only: false,
                placeholder: String::new(),
                whole_number: q.kind == QuestionType::Integer,
                value: value.unwrap_or_default(),
            }
        })
        .collect()
}

/// What the payslips say about the home office question: the L16's days as the fixed answer, else the sum of
/// all twelve months as its answer, a partial sum as the placeholder, beside a typed answer only for comparison.
pub fn home_office_source(question: &mut QuestionView, office: &HomeOffice, typed: bool) {
    let days = office.days;
    question.read_only = office.annual;
    question.source = Some(if office.annual {
        crate::tr!(
            "From the annual payslip (L16); change it there",
            "Vom Jahreslohnzettel (L16); dort änderbar"
        )
    } else if typed {
        crate::tr!(
            "Typed; the payslips say {days}",
            "Getippt; die Lohnzettel sagen {days}"
        )
    } else if office.complete() {
        crate::tr!(
            "Sum of the 12 payslips; type to change it",
            "Summe der 12 Lohnzettel; tipp, um sie zu ändern"
        )
    } else {
        let through = office.months.last().map_or("", |m| date::month_name(*m));
        let missing = office.first_missing().map_or("", date::month_name);
        question.placeholder = days.to_string();
        crate::tr!(
            "Payslips so far: {days} through {through}; {missing} missing",
            "Lohnzettel bisher: {days} bis {through}; {missing} fehlt"
        )
    });
}

/// `2 drafts to finish · 1 invoice and 2 answers missing`, with the share of done facts in percent.
pub fn progress_text(
    facts: &Facts,
    unanswered: usize,
    questions: usize,
    year_over: bool,
) -> (String, u32) {
    let mut missing = Vec::new();
    let invoices = facts.missing_invoices;
    if invoices > 0 {
        missing.push(crate::tr_plural!(
            invoices,
            "{invoices} invoice",
            "{invoices} invoices",
            "{invoices} Rechnung",
            "{invoices} Rechnungen"
        ));
    }
    if unanswered > 0 {
        missing.push(crate::tr_plural!(
            unanswered,
            "{unanswered} answer",
            "{unanswered} answers",
            "{unanswered} Antwort",
            "{unanswered} Antworten"
        ));
    }
    let mut parts = Vec::new();
    let drafts = facts.drafts;
    if drafts > 0 {
        parts.push(crate::tr_plural!(
            drafts,
            "{drafts} draft to finish",
            "{drafts} drafts to finish",
            "{drafts} Entwurf fertigzumachen",
            "{drafts} Entwürfe fertigzumachen"
        ));
    }
    if !missing.is_empty() {
        let only_one = invoices + unanswered == 1;
        let list = missing.join(&crate::tr!(" and ", " und "));
        parts.push(if only_one {
            crate::tr!("{list} missing", "{list} fehlt")
        } else {
            crate::tr!("{list} missing", "{list} fehlen")
        });
    }
    let open = facts.drafts + facts.missing_invoices + unanswered;
    let done = facts.finished + (questions - unanswered);
    let percent = (done * 100)
        .checked_div(open + done)
        .map_or(100, |p| p as u32);
    let text = if !parts.is_empty() {
        parts.join(" · ")
    } else if year_over {
        crate::tr!("Ready to close", "Bereit zum Abschließen")
    } else {
        crate::tr!("Nothing open", "Nichts offen")
    };
    (text, percent)
}

/// One view per visible item in rules-file order; `shown` decides which of its rows the filter keeps.
#[allow(clippy::too_many_arguments)]
pub fn kennzahlen(
    year: i32,
    ruleset: &Ruleset,
    facts: &Facts,
    given: &HashMap<String, i64>,
    filtering: bool,
    shown: &dyn Fn(&Placed, &Item) -> bool,
    format: NumberFormat,
) -> Vec<KennzahlView> {
    ruleset
        .items
        .iter()
        .filter(|i| i.visible)
        .map(|item| {
            let own: Vec<&Placed> = facts.placed.iter().filter(|p| p.item == item.key).collect();
            let total = own.iter().map(|p| p.cents).sum();
            KennzahlView {
                key: item.key.clone(),
                kz: item.kz.clone(),
                name: item.display_name().to_string(),
                label: item.display_label().to_string(),
                examples: item.display_examples().map(str::to_string),
                copy: copy_value(total),
                total: eur(total, format),
                note: if is_countable(item) {
                    (!own.is_empty())
                        .then(|| notes::note(item, &ruleset.questions, given, total, format))
                        .flatten()
                } else {
                    Some(crate::tr!(
                        "Reported by others; shown for reference, never counted here",
                        "Von anderen gemeldet; nur zur Information, hier nie gezählt"
                    ))
                },
                hint: item.display_note().map(str::to_string),
                rows: own
                    .into_iter()
                    .filter(|p| shown(p, item))
                    .map(|p| p.row.clone())
                    .collect(),
                add: match item.kind {
                    ItemKind::Documents => Some(AddKind::Document),
                    ItemKind::Amount => Some(AddKind::Amount),
                    ItemKind::Trips => Some(AddKind::Trip),
                    ItemKind::ReportedByOthers => None,
                },
                rate: (item.kind == ItemKind::Trips)
                    .then(|| entries::rate_on(ruleset, &item.key, &format!("{year}-07-01")))
                    .flatten()
                    .map(|cents| format!("× {} / km", eur(cents, format))),
                reported: !is_countable(item),
                link: item.link.as_ref().map(|l| l.display_label().to_string()),
                hidden: false,
            }
        })
        .filter(|k| !filtering || !k.rows.is_empty())
        .collect()
}

fn month_of(date: Option<&str>) -> u32 {
    date.and_then(date::parse).map_or(0, |day| day.month())
}

/// "Whole year" first (rows without a month, such as slices of earlier purchases), then each month. A document
/// with linked lines shows once per line, in the month the money left (`payments`).
pub fn months(
    placed: &[&Placed],
    payments: &HashMap<String, Vec<Payment>>,
    format: NumberFormat,
) -> Vec<MonthView> {
    // Month 0 holds the whole-year rows.
    let mut by_month: BTreeMap<u32, Vec<(i64, YearRow)>> = BTreeMap::new();
    for p in placed {
        match payments.get(&p.row.id) {
            Some(lines) => {
                for line in lines {
                    let row = YearRow {
                        detail: line.detail.clone(),
                        amount: eur(line.cents, format),
                        ..p.row.clone()
                    };
                    let month = month_of(Some(&line.date));
                    by_month.entry(month).or_default().push((line.cents, row));
                }
            }
            None => {
                let month = month_of(p.date.as_deref());
                by_month
                    .entry(month)
                    .or_default()
                    .push((p.cents, p.row.clone()));
            }
        }
    }
    by_month
        .into_iter()
        .map(|(month, rows)| MonthView {
            label: if month == 0 {
                crate::tr!("Whole year", "Ganzes Jahr")
            } else {
                date::month_name(month).to_string()
            },
            total: eur(rows.iter().map(|(cents, _)| cents).sum(), format),
            rows: rows.into_iter().map(|(_, row)| row).collect(),
        })
        .collect()
}

pub fn pauschale_note(ruleset: &Ruleset, total: i64, format: NumberFormat) -> Option<String> {
    ruleset
        .settings
        .werbungskostenpauschale
        .as_ref()
        .filter(|p| total < p.0)
        .map(|p| {
            crate::tr!(
                "Below the {} Werbungskostenpauschale, which the tax office applies anyway.",
                "Unter der Werbungskostenpauschale von {}, die das Finanzamt ohnehin anrechnet.",
                eur(p.0, format)
            )
        })
}

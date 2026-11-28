//! The Today steps, one builder per kind of open work; `today_view` orders them.

use super::{Step, StepTarget, last_statement_end};
use crate::accounts;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::i18n::joined;
use crate::notify::Permission;
use crate::payslips::{self, ANNUAL};
use crate::statements::view::{AccountState, Coverage};
use crate::year::page::{AttentionKind, YearPage};
use crate::{tr, tr_plural};
use chrono::{Datelike, NaiveDate};

pub(super) fn review_step(db: &Db) -> AppResult<Option<Step>> {
    let waiting = db.read(crate::review::undecided_by_account)?;
    let count: u32 = waiting.values().sum();
    if count == 0 {
        return Ok(None);
    }
    let names: Vec<String> = db
        .read(accounts::rows)?
        .into_iter()
        .filter(|a| waiting.get(&a.id).is_some_and(|n| *n > 0))
        .map(|a| a.name)
        .collect();
    let minutes = (count as usize).div_ceil(6).max(1);
    let from = joined(&names);
    Ok(Some(Step {
        key: "review".into(),
        title: tr_plural!(
            count,
            "{count} line to review",
            "{count} lines to review",
            "{count} Buchung zu prüfen",
            "{count} Buchungen zu prüfen"
        ),
        detail: tr_plural!(
            minutes,
            "about {minutes} minute",
            "about {minutes} minutes",
            "etwa {minutes} Minute",
            "etwa {minutes} Minuten"
        ),
        line: if db
            .read(crate::rules::store::decisions)?
            .values()
            .any(|d| d.rule_id.is_some())
        {
            tr!(
                "From {from}. Rules decided the rest.",
                "Von {from}. Den Rest haben Regeln entschieden."
            )
        } else {
            tr!("From {from}.", "Von {from}.")
        },
        button: tr!("Start Review", "Prüfen starten"),
        target: StepTarget::Review,
    }))
}

/// An account whose statement chain has a hole: the step names the missing statement.
fn gap_step(view: &Coverage) -> Option<Step> {
    let account = view
        .accounts
        .iter()
        .find(|a| a.state == AccountState::Gap)?;
    let note = account.note.clone()?;
    let name = &account.name;
    Some(Step {
        key: "gap".into(),
        title: tr!(
            "A {name} statement is missing",
            "Ein Kontoauszug von {name} fehlt"
        ),
        detail: tr!(
            "import it to close the gap",
            "importiere ihn, um die Lücke zu schließen"
        ),
        line: note,
        button: tr!("Import Statement…", "Kontoauszug importieren …"),
        target: StepTarget::Import,
    })
}

pub(super) fn import_step(db: &Db, view: &Coverage, order: DateOrder) -> AppResult<Option<Step>> {
    let Some(behind) = view
        .accounts
        .iter()
        .find(|a| a.state == AccountState::Behind)
    else {
        return Ok(gap_step(view));
    };
    let name = &behind.name;
    let (title, detail, line) = match last_statement_end(db, &behind.id)? {
        Some(end) => {
            let ends = date::day_month(end, order);
            let state = &behind.state_label;
            let lower = state.to_lowercase();
            (
                tr!(
                    "{name} statement is {lower}",
                    "Kontoauszug von {name}: {state}"
                ),
                tr!("last one ends {ends}", "der letzte endet am {ends}"),
                tr!(
                    "Its last statement ends on {ends}.",
                    "Sein letzter Kontoauszug endet am {ends}."
                ),
            )
        }
        None => (
            tr!(
                "{name} has no statement yet",
                "{name} hat noch keinen Kontoauszug"
            ),
            tr!("import its first one", "importiere den ersten"),
            tr!(
                "Import its first statement to see its lines.",
                "Importiere den ersten Kontoauszug, um seine Buchungen zu sehen."
            ),
        ),
    };
    Ok(Some(Step {
        key: "import".into(),
        title,
        detail,
        line,
        button: tr!("Import Statement…", "Kontoauszug importieren …"),
        target: StepTarget::Import,
    }))
}

/// The first two distinct names, in order.
fn first_names(names: impl Iterator<Item = String>) -> String {
    let mut distinct: Vec<String> = Vec::new();
    for name in names {
        if !distinct.contains(&name) {
            distinct.push(name);
        }
        if distinct.len() == 2 {
            break;
        }
    }
    joined(&distinct)
}

pub(super) fn attach_step(page: &YearPage) -> Option<Step> {
    let year = page.year;
    let missing: Vec<_> = page
        .attention
        .iter()
        .filter(|a| a.kind == AttentionKind::MissingInvoice)
        .collect();
    let count = missing.len();
    (!missing.is_empty()).then(|| Step {
        key: "attach".into(),
        title: tr_plural!(
            count,
            "{count} invoice to attach",
            "{count} invoices to attach",
            "{count} Rechnung anzuhängen",
            "{count} Rechnungen anzuhängen"
        ),
        // An attention title reads `<payee> · <amount>`.
        detail: first_names(
            missing
                .iter()
                .map(|a| a.title.split(" · ").next().unwrap_or(&a.title).to_string()),
        ),
        line: tr!(
            "They count once their PDF is attached.",
            "Sie zählen, sobald ihr PDF angehängt ist."
        ),
        button: tr!("Show in Tax Year {year}", "Im Steuerjahr {year} zeigen"),
        target: StepTarget::Year {
            year,
            attention: Some(AttentionKind::MissingInvoice),
        },
    })
}

pub(super) fn questions_step(page: &YearPage) -> Option<Step> {
    let year = page.year;
    let open: Vec<&str> = page
        .questions
        .iter()
        .filter(|q| !q.answered)
        .map(|q| q.label.as_str())
        .collect();
    let count = open.len();
    (!open.is_empty()).then(|| Step {
        key: "questions".into(),
        title: tr_plural!(
            count,
            "{count} question for Tax year {year}",
            "{count} questions for Tax year {year}",
            "{count} Frage zum Steuerjahr {year}",
            "{count} Fragen zum Steuerjahr {year}"
        ),
        detail: open.join(" · "),
        line: tr!(
            "Numbers from your payslip (Lohnzettel). Hamster works out what they change.",
            "Zahlen von deinem Lohnzettel. Hamster rechnet aus, was sie ändern."
        ),
        button: tr!(
            "Answer in Tax Year {year}",
            "Im Steuerjahr {year} beantworten"
        ),
        target: StepTarget::Year {
            year,
            attention: None,
        },
    })
}

pub(super) fn draft_step(page: &YearPage) -> Option<Step> {
    let year = page.year;
    let drafts: Vec<_> = page
        .attention
        .iter()
        .filter(|a| a.kind == AttentionKind::Draft)
        .collect();
    let first = drafts.first()?;
    let count = drafts.len();
    let single = count == 1;
    Some(Step {
        key: "draft".into(),
        title: tr_plural!(
            count,
            "{count} draft to finish",
            "{count} drafts to finish",
            "{count} Entwurf fertigzumachen",
            "{count} Entwürfe fertigzumachen"
        ),
        detail: first_names(drafts.iter().map(|d| d.title.clone())),
        line: if single {
            tr!(
                "Finish it to lock its values for the tax year.",
                "Mach ihn fertig, damit seine Werte für das Steuerjahr feststehen."
            )
        } else {
            tr!(
                "Finish them to lock their values for the tax year.",
                "Mach sie fertig, damit ihre Werte für das Steuerjahr feststehen."
            )
        },
        button: if single {
            tr!("Open Draft", "Entwurf öffnen")
        } else {
            tr!("Show Drafts", "Entwürfe zeigen")
        },
        target: match (&first.document_id, single) {
            (Some(id), true) => StepTarget::Document {
                id: id.clone(),
                year,
            },
            _ => StepTarget::Year {
                year,
                attention: Some(AttentionKind::Draft),
            },
        },
    })
}

/// The payslips an open year still lacks, once it has one: the months already paid, and the annual payslip (L16)
/// once the year is over. With an L16 the months don't matter any more (ADR 0066).
pub(super) fn payslips_step(db: &Db, year: i32, today: NaiveDate) -> AppResult<Option<Step>> {
    let rows = db.read(|c| payslips::payslips(c, year))?;
    if rows.is_empty() || rows.iter().any(|p| p.month == ANNUAL) {
        return Ok(None);
    }
    let over = year < today.year();
    let due = if over {
        12
    } else if year == today.year() {
        today.month() - 1
    } else {
        0
    };
    let missing: Vec<String> = (1..=due)
        .filter(|m| !rows.iter().any(|p| p.month == *m))
        .map(payslips::period_name)
        .collect();
    let count = missing.len();
    let months = missing.join(" · ");
    let (title, detail, line) = if over {
        (
            tr!(
                "Annual payslip (L16) {year} missing",
                "Jahreslohnzettel (L16) {year} fehlt"
            ),
            if missing.is_empty() {
                tr!("Arrives early in the year", "Kommt Anfang des Jahres")
            } else {
                tr!("Or the months: {months}", "Oder die Monate: {months}")
            },
            tr!(
                "Its values replace the months' in the tax year.",
                "Seine Werte ersetzen die der Monate im Steuerjahr."
            ),
        )
    } else if count > 0 {
        (
            tr_plural!(
                count,
                "1 payslip missing for {year}",
                "{count} payslips missing for {year}",
                "1 Lohnzettel fehlt für {year}",
                "{count} Lohnzettel fehlen für {year}"
            ),
            months,
            tr!(
                "Hamster checks each month against the ones before and sums the year.",
                "Hamster prüft jeden Monat gegen die davor und summiert das Jahr."
            ),
        )
    } else {
        return Ok(None);
    };
    Ok(Some(Step {
        key: "payslips".into(),
        title,
        detail,
        line,
        button: tr!("Open Payslips", "Lohnzettel öffnen"),
        target: StepTarget::Payslips,
    }))
}

/// Notifications that could pass unseen: off, never allowed, or banners that disappear (ADR 0093).
pub(super) fn notifications_step(permission: Permission) -> Option<Step> {
    let (title, line, button) = match permission {
        Permission::Temporary => (
            tr!(
                "Make Hamster’s notifications persistent",
                "Stelle Hamsters Mitteilungen auf dauerhaft"
            ),
            tr!(
                "They are set to Temporary, so a reminder disappears while you’re away. Choose Persistent.",
                "Sie stehen auf Vorübergehend, so verschwindet eine Erinnerung, während du weg bist. Wähle Dauerhaft."
            ),
            tr!("Open System Settings", "Systemeinstellungen öffnen"),
        ),
        Permission::Off => (
            tr!(
                "Allow Hamster’s notifications",
                "Erlaube Hamsters Mitteilungen"
            ),
            tr!(
                "Reminders can’t reach you while they are off. Turn them on and choose Persistent.",
                "Erinnerungen erreichen dich nicht, solange sie aus sind. Schalte sie ein und wähle Dauerhaft."
            ),
            tr!("Open System Settings", "Systemeinstellungen öffnen"),
        ),
        Permission::NotAsked => (
            tr!(
                "Allow Hamster’s notifications",
                "Erlaube Hamsters Mitteilungen"
            ),
            tr!(
                "macOS asks once. Then choose Persistent, so reminders stay until you see them.",
                "macOS fragt einmal. Wähle danach Dauerhaft, damit Erinnerungen bleiben, bis du sie siehst."
            ),
            tr!("Allow Notifications", "Mitteilungen erlauben"),
        ),
        Permission::Persistent | Permission::Unknown => return None,
    };
    Some(Step {
        key: "notifications".into(),
        title,
        detail: tr!("in System Settings", "in den Systemeinstellungen"),
        line,
        button,
        target: StepTarget::Notifications,
    })
}

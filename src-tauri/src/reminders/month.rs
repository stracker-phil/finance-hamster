//! The month reminder: from the 7th, until every account's statements reach the end of the previous month and
//! Review holds no line from it or before, told again every 48 hours.

use chrono::{Datelike, NaiveDate, TimeDelta};

use super::Due;
use crate::accounts;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::i18n::joined;
use crate::notify::Notification;
use crate::rules::store as decisions;
use crate::statements::store as statements;
use crate::taxyears::TrackedFrom;
use crate::{tr, tr_plural};

/// The reminder starts on this day of the month after.
const DUE_DAY: u32 = 7;

pub const REPEAT: TimeDelta = TimeDelta::hours(48);

/// The accounts whose statements stop before `end`, by name. An account without statements has not started yet.
fn behind(db: &Db, end: NaiveDate) -> AppResult<Vec<String>> {
    let mut names = Vec::new();
    for account in db.read(accounts::rows)? {
        let last_day = account
            .closed_on
            .as_deref()
            .and_then(date::parse)
            .map_or(end, |closed| closed.min(end));
        let opened_later = account
            .opened_on
            .as_deref()
            .and_then(date::parse)
            .is_some_and(|opened| opened > last_day);
        if opened_later {
            continue;
        }
        let reached = super::last_statement_end(db, &account.id)?;
        if reached.is_some_and(|reached| reached < last_day) {
            names.push(account.name);
        }
    }
    Ok(names)
}

/// Lines waiting in Review dated up to `end`, without those before the first tax year.
fn waiting(db: &Db, end: NaiveDate) -> AppResult<usize> {
    let tracked = db.read(TrackedFrom::load)?;
    let decided = db.read(decisions::decisions)?;
    let end = date::iso(end);
    Ok(db
        .read(statements::all_transactions)?
        .iter()
        .filter(|t| !decided.contains_key(&t.id))
        .filter(|t| tracked.keeps(&t.value_date) && t.value_date <= end)
        .count())
}

/// What is missing: the accounts behind `end` and the lines waiting; None when nothing is.
fn body(behind: &[String], waiting: usize, end: NaiveDate, order: DateOrder) -> Option<String> {
    let mut parts = Vec::new();
    if !behind.is_empty() {
        let names = joined(behind);
        let day = date::day_month(end, order);
        parts.push(tr!(
            "Import the statements of {names} up to {day}.",
            "Importiere bis {day} die Kontoauszüge von {names}."
        ));
    }
    if waiting > 0 {
        parts.push(tr_plural!(
            waiting,
            "{waiting} line waits in Review.",
            "{waiting} lines wait in Review.",
            "{waiting} Buchung wartet in Prüfen.",
            "{waiting} Buchungen warten in Prüfen."
        ));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// The reminder for the month before `today`'s, when it is due and not done.
pub fn due(db: &Db, today: NaiveDate, order: DateOrder) -> AppResult<Option<Due>> {
    if today.day() < DUE_DAY {
        return Ok(None);
    }
    let Some(end) = today.with_day(1).and_then(|d| d.pred_opt()) else {
        return Ok(None);
    };
    let Some(body) = body(&behind(db, end)?, waiting(db, end)?, end, order) else {
        return Ok(None);
    };
    let month = date::month(end);
    Ok(Some(Due {
        key: format!("month:{}-{:02}", end.year(), end.month()),
        notification: Notification {
            title: tr!(
                "Finish {month} in Hamster",
                "Schließe den {month} in Hamster ab"
            ),
            body,
        },
        every: Some(REPEAT),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::AccountRow;
    use crate::db::{Change, Op, Source};
    use crate::i18n::with_lang;
    use crate::rules::store::{Action, DECISIONS, DecisionRow};
    use crate::settings::Language;
    use crate::statements::store::{STATEMENTS, StatementRow, TRANSACTIONS, TransactionRow};
    use crate::test_support::subscriptions::{day, imported};
    use crate::year::tests::{debit, insert};

    const ORDER: DateOrder = DateOrder::DayFirst;

    fn statement_ending(db: &Db, account_id: &str, to: &str) {
        insert(
            db,
            STATEMENTS,
            &StatementRow {
                id: format!("statement-{account_id}"),
                account_id: account_id.into(),
                number: 11,
                year: 2026,
                from_date: "2026-01-01".into(),
                to_date: to.into(),
                old_balance: 0,
                credits: 0,
                debits: 0,
                new_balance: 0,
                layout: "sparkasse".into(),
                file_hash: format!("hash-{account_id}"),
                file: format!("statements/2026/{account_id}.pdf"),
                pages: 1,
                imported_at: 1,
            },
        );
    }

    fn add_line(db: &Db, n: u32, date: &str) {
        insert(
            db,
            TRANSACTIONS,
            &TransactionRow {
                statement_id: "statement-account-1".into(),
                row: n as _,
                ..debit(&format!("line-{n}"), date, -1_000, "CAFE LINDE")
            },
        );
    }

    fn decide(db: &Db, n: u32) {
        insert(
            db,
            DECISIONS,
            &DecisionRow {
                id: format!("line-{n}"),
                kind: Action::Ignore,
                item_key: None,
                subscription_id: None,
                document_id: None,
                rule_id: None,
                decided_at: 1,
            },
        );
    }

    fn set_period(db: &Db, account_id: &str, opened: Option<&str>, closed: Option<&str>) {
        let before: AccountRow = db
            .read(accounts::rows)
            .unwrap()
            .into_iter()
            .find(|a| a.id == account_id)
            .unwrap();
        let after = AccountRow {
            opened_on: opened.map(Into::into),
            closed_on: closed.map(Into::into),
            ..before.clone()
        };
        db.write(
            Op::new(
                "Set period",
                vec![Change::update(accounts::TABLE, &before, &after).unwrap()],
            ),
            Source::Seed,
        )
        .unwrap();
    }

    fn december(day_of_month: u32) -> NaiveDate {
        day(2026, 12, day_of_month)
    }

    fn due_on(db: &Db, on: NaiveDate) -> Option<Due> {
        due(db, on, ORDER).unwrap()
    }

    fn body_on(db: &Db, on: NaiveDate) -> Option<String> {
        due_on(db, on).map(|d| d.notification.body)
    }

    #[test]
    fn nothing_is_due_before_the_seventh_and_the_month_before_is_due_from_it() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-10-21");

        for (on, expected) in [
            (december(1), None),
            (december(6), None),
            (december(7), Some("month:2026-11")),
            (december(31), Some("month:2026-11")),
            (day(2027, 1, 6), None),
            (day(2027, 1, 7), Some("month:2026-12")),
        ] {
            let key = due_on(&db, on).map(|d| d.key);
            assert_eq!(key.as_deref(), expected, "{on}");
        }
    }

    #[test]
    fn the_reminder_names_the_accounts_behind_and_repeats_every_48_hours() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-10-21");

        assert_eq!(
            due_on(&db, december(7)),
            Some(Due {
                key: "month:2026-11".into(),
                notification: Notification {
                    title: "Finish November in Hamster".into(),
                    body: "Import the statements of Private up to 30 Nov.".into(),
                },
                every: Some(TimeDelta::hours(48)),
            })
        );
    }

    #[test]
    fn several_accounts_behind_are_named_together_and_those_up_to_date_are_left_out() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-10-21");
        statement_ending(&db, "account-2", "2026-11-29");
        statement_ending(&db, "account-3", "2026-11-30");

        assert_eq!(
            body_on(&db, december(7)).as_deref(),
            Some("Import the statements of Private and Household up to 30 Nov.")
        );
    }

    #[test]
    fn the_date_follows_the_date_order() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-10-21");

        let body = due(&db, december(7), DateOrder::MonthFirst)
            .unwrap()
            .map(|d| d.notification.body);

        assert_eq!(
            body.as_deref(),
            Some("Import the statements of Private up to Nov 30.")
        );
    }

    #[test]
    fn the_reminder_reads_in_german_when_the_language_is_german() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-10-21");
        add_line(&db, 1, "2026-11-12");

        let told = with_lang(Language::De, || due_on(&db, december(7)));

        let body = "Importiere bis 30. Nov. die Kontoauszüge von Private. \
                    1 Buchung wartet in Prüfen.";
        assert_eq!(
            told.map(|d| d.notification),
            Some(Notification {
                title: "Schließe den November in Hamster ab".into(),
                body: body.into(),
            })
        );
    }

    #[test]
    fn an_account_without_statements_does_not_make_it_due() {
        let (_dir, db) = imported(&[]);

        assert_eq!(due_on(&db, december(7)), None);
    }

    #[test]
    fn a_closed_account_needs_statements_only_up_to_its_closing_day() {
        for (closed, ended, expected) in [
            ("2026-11-10", "2026-11-10", false),
            ("2026-11-10", "2026-11-09", true),
            ("2026-10-21", "2026-10-21", false),
            ("2026-12-15", "2026-11-29", true),
            ("2026-12-15", "2026-11-30", false),
        ] {
            let (_dir, db) = imported(&[]);
            statement_ending(&db, "account-1", ended);
            set_period(&db, "account-1", None, Some(closed));

            assert_eq!(
                due_on(&db, december(7)).is_some(),
                expected,
                "closed {closed}, statements to {ended}"
            );
        }
    }

    #[test]
    fn an_account_opened_after_the_month_end_is_ignored() {
        for (opened, expected) in [("2026-12-01", false), ("2026-11-30", true)] {
            let (_dir, db) = imported(&[]);
            statement_ending(&db, "account-1", "2026-10-21");
            set_period(&db, "account-1", Some(opened), None);

            assert_eq!(
                due_on(&db, december(7)).is_some(),
                expected,
                "opened {opened}"
            );
        }
    }

    #[test]
    fn lines_waiting_in_review_up_to_the_month_end_make_it_due_and_are_counted() {
        for (dates, expected) in [
            (vec!["2026-11-30"], "1 line waits in Review."),
            (vec!["2026-11-03", "2026-11-30"], "2 lines wait in Review."),
            (
                vec!["2026-03-01", "2026-10-15", "2026-11-30"],
                "3 lines wait in Review.",
            ),
        ] {
            let (_dir, db) = imported(&[]);
            statement_ending(&db, "account-1", "2026-11-30");
            for (n, date) in dates.iter().enumerate() {
                add_line(&db, n as u32 + 1, date);
            }

            assert_eq!(
                body_on(&db, december(7)).as_deref(),
                Some(expected),
                "{dates:?}"
            );
        }
    }

    #[test]
    fn lines_after_the_month_end_decided_lines_and_lines_before_the_first_tax_year_do_not_count() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-11-30");
        add_line(&db, 1, "2026-12-01");
        add_line(&db, 2, "2026-11-12");
        decide(&db, 2);
        add_line(&db, 3, "2025-12-31");

        assert_eq!(due_on(&db, december(7)), None);
    }

    #[test]
    fn missing_statements_and_waiting_lines_are_joined_by_a_space() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-10-21");
        add_line(&db, 1, "2026-10-05");
        add_line(&db, 2, "2026-10-21");

        assert_eq!(
            body_on(&db, december(7)).as_deref(),
            Some("Import the statements of Private up to 30 Nov. 2 lines wait in Review.")
        );
    }

    #[test]
    fn it_is_no_longer_due_once_statements_reach_the_month_end_and_nothing_up_to_it_waits() {
        let (_dir, db) = imported(&[]);
        statement_ending(&db, "account-1", "2026-12-03");
        add_line(&db, 1, "2026-11-12");
        decide(&db, 1);
        add_line(&db, 2, "2026-12-02");

        assert_eq!(due_on(&db, december(7)), None);
    }
}

//! The payout's check against the bank statements (ADR 0068), through the payslip views on statements and
//! credits in a temp database.

use serde::Serialize;
use serde_json::json;
use tempfile::TempDir;

use super::check::PayslipCheck;
use super::edit::{self, PayslipAmount, PayslipEdit};
use super::{form_view, view};
use crate::db::{Change, Db, Op, Source};
use crate::i18n::with_lang;
use crate::settings::{Language, NumberFormat};
use crate::statements::import_tests::open_with_accounts;
use crate::statements::store::{STATEMENTS, StatementRow, TRANSACTIONS, TransactionRow};

const NOW: i64 = 1_700_000_000;
const DOT: NumberFormat = NumberFormat::DotDecimal;
const COMMA: NumberFormat = NumberFormat::CommaDecimal;

const EMPLOYER: (&str, &str) = ("Example Corp", "AT00 0000 0000 0000 0001");
const OTHER: (&str, &str) = ("Sample Ltd", "AT00 0000 0000 0000 0002");

const NOT_COVERED: &str = "No bank statement covers 15 Mar 2026 \u{2013} 14 Apr 2026 yet";
const NO_CREDIT: &str = "No credit of 2,000.00 between 15 Mar 2026 and 14 Apr 2026";

fn insert(db: &Db, table: &str, rows: &[impl Serialize]) {
    let changes = rows
        .iter()
        .map(|r| Change::insert(table, r).unwrap())
        .collect();
    db.write(Op::new("Insert", changes), Source::Seed).unwrap();
}

/// A statement of the account for the period, `YYYY-MM-DD` both ends.
fn cover(db: &Db, account: &str, from: &str, to: &str) -> StatementRow {
    cover_numbered(
        db,
        account,
        from.replace('-', "").parse().unwrap(),
        from,
        to,
    )
}

/// As `cover`, with the statement's number; consecutive numbers make statements follow each other.
fn cover_numbered(db: &Db, account: &str, number: u32, from: &str, to: &str) -> StatementRow {
    let row = StatementRow {
        id: format!("{account}-{from}"),
        account_id: account.into(),
        number,
        year: from[..4].parse().unwrap(),
        from_date: from.into(),
        to_date: to.into(),
        old_balance: 0,
        credits: 0,
        debits: 0,
        new_balance: 0,
        layout: "sparkasse".into(),
        file_hash: format!("hash-{account}-{from}"),
        file: format!("statements/2026/{account}-{from}.pdf"),
        pages: 1,
        imported_at: 1,
    };
    insert(db, STATEMENTS, std::slice::from_ref(&row));
    row
}

fn credit(
    on: &StatementRow,
    id: &str,
    date: &str,
    cents: i64,
    who: (&str, &str),
) -> TransactionRow {
    TransactionRow {
        id: id.into(),
        statement_id: on.id.clone(),
        account_id: on.account_id.clone(),
        page: 1,
        row: 1,
        value_date: date.into(),
        cents,
        text: "Credit".into(),
        extra: "[]".into(),
        counterparty: Some(who.0.into()),
        counterparty_iban: Some(who.1.into()),
        card_kind: None,
        card_date: None,
        card_time: None,
        merchant: None,
        original_cents: None,
        original_currency: None,
        fx_fee: None,
        fx_rate: None,
        fx_date: None,
        transfer: false,
    }
}

fn add_lines(db: &Db, lines: &[TransactionRow]) {
    insert(db, TRANSACTIONS, lines);
}

fn payslip_with(db: &Db, dir: &TempDir, month: u32, amounts: &[(PayslipAmount, &str)]) -> String {
    let id = edit::add(db, dir.path(), 2026, month, None, NOW).unwrap().1;
    for (name, value) in amounts {
        let change = PayslipEdit::Amount {
            name: *name,
            value: (*value).into(),
        };
        edit::edit(db, &id, &change).unwrap().unwrap();
    }
    id
}

fn paying(db: &Db, dir: &TempDir, month: u32, payout: &str) -> String {
    payslip_with(db, dir, month, &[(PayslipAmount::Payout, payout)])
}

/// January and February paid 2,000.00 by the employer, which is how the employer becomes known.
fn employer_paid_two_months(db: &Db, dir: &TempDir, on: &StatementRow) {
    paying(db, dir, 1, "2000");
    paying(db, dir, 2, "2000");
    add_lines(
        db,
        &[
            credit(on, "jan", "2026-01-28", 200_000, EMPLOYER),
            credit(on, "feb", "2026-02-27", 200_000, EMPLOYER),
        ],
    );
}

fn checked(db: &Db, month: u32) -> (Option<PayslipCheck>, String) {
    let year = view::year_view(db, 2026, DOT).unwrap();
    let month = &year.months[month as usize - 1];
    (month.bank, month.bank_note.clone())
}

fn same(note: &str) -> (Option<PayslipCheck>, String) {
    (Some(PayslipCheck::Same), note.into())
}

fn odd(note: &str) -> (Option<PayslipCheck>, String) {
    (Some(PayslipCheck::Odd), note.into())
}

fn none() -> (Option<PayslipCheck>, String) {
    (None, String::new())
}

fn payout_field(db: &Db, id: &str) -> (Option<PayslipCheck>, String) {
    let view = form_view::payslip_view(db, id, DOT).unwrap();
    let field = view
        .amounts
        .into_iter()
        .find(|f| f.name == PayslipAmount::Payout)
        .unwrap();
    (field.check, field.check_note)
}

mod arrival {
    use super::*;

    #[test]
    fn a_credit_equal_to_the_payout_inside_the_window_confirms_it_with_date_and_sender() {
        for (date, note) in [
            ("2026-03-15", "Arrived on 15 Mar 2026 from Example Corp"),
            ("2026-03-28", "Arrived on 28 Mar 2026 from Example Corp"),
            ("2026-04-14", "Arrived on 14 Apr 2026 from Example Corp"),
        ] {
            let (dir, db) = open_with_accounts();
            let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
            paying(&db, &dir, 3, "2000");
            add_lines(&db, &[credit(&main, "pay", date, 200_000, EMPLOYER)]);

            assert_eq!(checked(&db, 3), same(note), "{date}");
        }
    }

    #[test]
    fn a_credit_the_day_before_or_the_day_after_the_window_does_not_count() {
        for date in ["2026-03-14", "2026-04-15"] {
            let (dir, db) = open_with_accounts();
            let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
            paying(&db, &dir, 3, "2000");
            add_lines(&db, &[credit(&main, "pay", date, 200_000, EMPLOYER)]);

            assert_eq!(checked(&db, 3), odd(NO_CREDIT), "{date}");
        }
    }

    #[test]
    fn a_credit_one_cent_off_does_not_confirm_the_payout() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-03-28", 199_999, EMPLOYER)],
        );

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }

    #[test]
    fn two_credits_from_the_same_sender_adding_up_to_the_payout_confirm_it() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[
                credit(&main, "one", "2026-03-28", 120_000, EMPLOYER),
                credit(&main, "two", "2026-03-30", 80_000, EMPLOYER),
            ],
        );

        assert_eq!(
            checked(&db, 3),
            same("Arrived in two credits from Example Corp")
        );
    }

    #[test]
    fn two_credits_from_different_senders_adding_up_to_the_payout_do_not_confirm_it() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[
                credit(&main, "one", "2026-03-28", 120_000, EMPLOYER),
                credit(&main, "two", "2026-03-30", 80_000, OTHER),
            ],
        );

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }

    #[test]
    fn transfers_and_debits_never_match() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[
                TransactionRow {
                    transfer: true,
                    ..credit(&main, "own", "2026-03-28", 200_000, EMPLOYER)
                },
                credit(&main, "out", "2026-03-29", -200_000, EMPLOYER),
            ],
        );

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }

    #[test]
    fn a_transfer_does_not_count_towards_two_credits_adding_up() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[
                credit(&main, "one", "2026-03-28", 120_000, EMPLOYER),
                TransactionRow {
                    transfer: true,
                    ..credit(&main, "two", "2026-03-30", 80_000, EMPLOYER)
                },
            ],
        );

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }
}

mod coverage {
    use super::*;

    #[test]
    fn a_window_is_covered_only_by_statements_that_reach_both_ends_without_a_gap() {
        let cases: [(&[(&str, &str)], &str); 8] = [
            (&[], NOT_COVERED),
            (&[("2026-03-01", "2026-04-13")], NOT_COVERED),
            (&[("2026-03-16", "2026-04-30")], NOT_COVERED),
            (
                &[("2026-03-01", "2026-03-31"), ("2026-04-02", "2026-04-30")],
                NOT_COVERED,
            ),
            (&[("2026-03-15", "2026-04-14")], NO_CREDIT),
            (
                &[("2026-03-01", "2026-03-31"), ("2026-04-01", "2026-04-30")],
                NO_CREDIT,
            ),
            (
                &[("2026-04-01", "2026-04-30"), ("2026-03-01", "2026-03-31")],
                NO_CREDIT,
            ),
            (
                &[("2026-03-01", "2026-04-30"), ("2026-03-10", "2026-03-20")],
                NO_CREDIT,
            ),
        ];
        for (periods, note) in cases {
            let (dir, db) = open_with_accounts();
            for (from, to) in periods {
                cover(&db, "account-1", from, to);
            }
            paying(&db, &dir, 3, "2000");

            assert_eq!(checked(&db, 3), odd(note), "{periods:?}");
        }
    }

    #[test]
    fn consecutive_statements_cover_the_quiet_days_between_them() {
        let (dir, db) = open_with_accounts();
        cover_numbered(&db, "account-1", 3, "2026-03-01", "2026-03-31");
        cover_numbered(&db, "account-1", 4, "2026-04-05", "2026-04-30");
        paying(&db, &dir, 3, "2000");

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }

    #[test]
    fn statements_with_a_number_missing_between_them_leave_the_days_uncovered() {
        let (dir, db) = open_with_accounts();
        cover_numbered(&db, "account-1", 3, "2026-03-01", "2026-03-31");
        cover_numbered(&db, "account-1", 5, "2026-04-05", "2026-04-30");
        paying(&db, &dir, 3, "2000");

        assert_eq!(checked(&db, 3), odd(NOT_COVERED));
    }

    #[test]
    fn statements_of_two_accounts_do_not_complete_each_other_while_the_employer_is_unknown() {
        let (dir, db) = open_with_accounts();
        cover(&db, "account-1", "2026-03-01", "2026-03-31");
        cover(&db, "account-2", "2026-04-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");

        assert_eq!(checked(&db, 3), odd(NOT_COVERED));
    }

    #[test]
    fn without_a_known_employer_any_accounts_statements_cover_the_window() {
        let (dir, db) = open_with_accounts();
        cover(&db, "account-2", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }

    #[test]
    fn once_the_employer_is_known_only_the_accounts_it_pays_into_must_cover_the_window() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-01-01", "2026-03-31");
        cover(&db, "account-2", "2026-03-01", "2026-04-30");
        employer_paid_two_months(&db, &dir, &main);
        paying(&db, &dir, 3, "2000");

        assert_eq!(checked(&db, 3), odd(NOT_COVERED));
    }
}

mod mismatch {
    use super::*;

    #[test]
    fn the_known_employer_paying_another_amount_is_named_with_what_it_paid_in_the_window() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-01-01", "2026-04-30");
        employer_paid_two_months(&db, &dir, &main);
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[
                credit(&main, "part-one", "2026-03-20", 50_000, EMPLOYER),
                credit(&main, "part-two", "2026-03-25", 60_000, EMPLOYER),
                credit(&main, "refund", "2026-03-22", 5_000, OTHER),
            ],
        );

        assert_eq!(
            checked(&db, 3),
            odd("Example Corp paid 1,100.00 between 15 Mar 2026 and 14 Apr 2026, not 2,000.00")
        );
    }

    #[test]
    fn the_employer_is_the_sender_with_the_most_exact_matches() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-01-01", "2026-04-30");
        employer_paid_two_months(&db, &dir, &main);
        paying(&db, &dir, 4, "500");
        add_lines(&db, &[credit(&main, "gift", "2026-04-20", 50_000, OTHER)]);
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[
                credit(&main, "short", "2026-03-20", 150_000, EMPLOYER),
                credit(&main, "gift-march", "2026-03-22", 7_000, OTHER),
            ],
        );

        assert_eq!(
            checked(&db, 3),
            odd("Example Corp paid 1,500.00 between 15 Mar 2026 and 14 Apr 2026, not 2,000.00")
        );
    }

    #[test]
    fn a_known_employer_that_paid_nothing_in_the_window_is_not_blamed_for_other_senders() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-01-01", "2026-04-30");
        employer_paid_two_months(&db, &dir, &main);
        paying(&db, &dir, 3, "2000");
        add_lines(&db, &[credit(&main, "other", "2026-03-22", 7_000, OTHER)]);

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }

    #[test]
    fn an_unknown_employer_leaves_the_missing_credit_as_the_reason() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[credit(&main, "other", "2026-03-22", 150_000, EMPLOYER)],
        );

        assert_eq!(checked(&db, 3), odd(NO_CREDIT));
    }
}

mod no_mark {
    use super::*;

    #[test]
    fn the_annual_payslip_a_month_without_payslip_and_a_payslip_without_amounts_have_no_mark() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-01-01", "2026-12-31");
        payslip_with(&db, &dir, 13, &[(PayslipAmount::Gross, "50000")]);
        let empty = payslip_with(&db, &dir, 7, &[]);
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-06-28", 200_000, EMPLOYER)],
        );

        assert_eq!(checked(&db, 13), none());
        assert_eq!(checked(&db, 6), none());
        assert_eq!(checked(&db, 7), none());
        assert_eq!(payout_field(&db, &empty), none());
    }
}

mod default_payout {
    use super::*;

    #[test]
    fn the_net_from_gross_minus_deductions_is_checked_when_no_payout_is_typed() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        let id = payslip_with(
            &db,
            &dir,
            3,
            &[
                (PayslipAmount::Gross, "3000"),
                (PayslipAmount::Social, "500"),
                (PayslipAmount::Tax, "300"),
            ],
        );
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-03-28", 220_000, EMPLOYER)],
        );

        let note = "Arrived on 28 Mar 2026 from Example Corp";
        assert_eq!(checked(&db, 3), same(note));
        assert_eq!(payout_field(&db, &id), same(note));
    }

    #[test]
    fn a_typed_payout_replaces_the_default_in_the_check() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        let id = payslip_with(
            &db,
            &dir,
            3,
            &[
                (PayslipAmount::Gross, "3000"),
                (PayslipAmount::Social, "500"),
                (PayslipAmount::Tax, "300"),
                (PayslipAmount::Payout, "1900"),
            ],
        );
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-03-28", 220_000, EMPLOYER)],
        );

        let note = "No credit of 1,900.00 between 15 Mar 2026 and 14 Apr 2026";
        assert_eq!(checked(&db, 3), odd(note));
        assert_eq!(payout_field(&db, &id), odd(note));
    }
}

mod views {
    use super::*;

    #[test]
    fn the_list_the_year_and_the_form_show_the_same_mark() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        let id = paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-03-28", 200_000, EMPLOYER)],
        );

        let listed = view::list(&db, "", DOT).unwrap();
        let month = listed[0].months.iter().find(|m| m.month == 3).unwrap();
        let expected = same("Arrived on 28 Mar 2026 from Example Corp");

        assert_eq!((month.bank, month.bank_note.clone()), expected);
        assert_eq!(checked(&db, 3), expected);
        assert_eq!(payout_field(&db, &id), expected);
    }

    #[test]
    fn the_mark_travels_with_camel_case_names() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-03-28", 200_000, EMPLOYER)],
        );

        let value = serde_json::to_value(view::year_view(&db, 2026, DOT).unwrap()).unwrap();

        assert_eq!(value["months"][2]["bank"], json!("same"));
        assert_eq!(
            value["months"][2]["bankNote"],
            json!("Arrived on 28 Mar 2026 from Example Corp")
        );
        assert_eq!(value["months"][3]["bank"], json!(null));
        assert_eq!(value["months"][3]["bankNote"], json!(""));
    }
}

mod language {
    use super::*;

    #[test]
    fn notes_are_written_in_german_with_german_dates_and_numbers() {
        let (dir, db) = open_with_accounts();
        let main = cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");
        paying(&db, &dir, 4, "2000");
        add_lines(
            &db,
            &[credit(&main, "pay", "2026-03-28", 200_000, EMPLOYER)],
        );

        let year = with_lang(Language::De, || view::year_view(&db, 2026, COMMA).unwrap());

        assert_eq!(
            (year.months[2].bank, year.months[2].bank_note.as_str()),
            (
                Some(PayslipCheck::Same),
                "Am 28. M\u{e4}rz 2026 von Example Corp eingegangen"
            )
        );
        assert_eq!(
            (year.months[3].bank, year.months[3].bank_note.as_str()),
            (
                Some(PayslipCheck::Odd),
                "Noch kein Kontoauszug deckt 15. Apr. 2026 \u{2013} 14. Mai 2026 ab"
            )
        );
    }

    #[test]
    fn the_missing_credit_note_uses_the_comma_number_format_in_german() {
        let (dir, db) = open_with_accounts();
        cover(&db, "account-1", "2026-03-01", "2026-04-30");
        paying(&db, &dir, 3, "2000");

        let year = with_lang(Language::De, || view::year_view(&db, 2026, COMMA).unwrap());

        assert_eq!(
            year.months[2].bank_note,
            "Keine Gutschrift \u{fc}ber 2.000,00 zwischen 15. M\u{e4}rz 2026 und 14. Apr. 2026"
        );
    }
}

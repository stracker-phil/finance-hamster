//! Payslips against a temp database and a temp config folder: adding, editing, deleting, the home office days
//! rule, the month guess and the views.

use serde_json::json;
use tempfile::TempDir;

use super::check::PayslipCheck;
use super::edit::{self, PayslipAmount, PayslipEdit};
use super::{
    HomeOffice, PayslipRow, form_view, guess, home_office, home_office_days,
    home_office_days_through, payslip, payslips, view,
};
use crate::db::{Change, Db, Op, Source};
use crate::error::AppError;
use crate::i18n::with_lang;
use crate::settings::{Language, NumberFormat};
use crate::statements::file_hash;
use crate::taxyears::{self, TaxYearRow, YearState};
use crate::test_support::temp_config_dir;

const NOW: i64 = 1_700_000_000;
const DOT: NumberFormat = NumberFormat::DotDecimal;
const COMMA: NumberFormat = NumberFormat::CommaDecimal;

fn open() -> (TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    (dir, db)
}

fn add(db: &Db, dir: &TempDir, month: u32) -> String {
    edit::add(db, dir.path(), 2026, month, None, NOW).unwrap().1
}

fn stored(db: &Db, id: &str) -> PayslipRow {
    db.read(|c| payslip(c, id)).unwrap().unwrap()
}

fn months_of(db: &Db, year: i32) -> Vec<u32> {
    db.read(|c| payslips(c, year))
        .unwrap()
        .iter()
        .map(|p| p.month)
        .collect()
}

fn amount(name: PayslipAmount, value: &str) -> PayslipEdit {
    PayslipEdit::Amount {
        name,
        value: value.into(),
    }
}

fn days(value: &str) -> PayslipEdit {
    PayslipEdit::HomeOfficeDays {
        value: value.into(),
    }
}

fn period(year: i32, month: u32) -> PayslipEdit {
    PayslipEdit::Period { year, month }
}

fn change(db: &Db, id: &str, change: PayslipEdit) {
    edit::edit(db, id, &change).unwrap().unwrap();
}

fn invalid_field(err: AppError) -> String {
    match err {
        AppError::InvalidField { field, .. } => field,
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

fn year_2026(db: &Db, state: YearState) {
    year_state(db, 2026, state);
}

fn year_state(db: &Db, year: i32, state: YearState) {
    let row = TaxYearRow {
        state,
        closed_at: (state == YearState::Closed).then_some(2),
        ..TaxYearRow::new(year, format!("{year} v1"), "{}".into(), 1)
    };
    db.write(
        Op::new(
            "Seed year",
            vec![Change::insert(taxyears::TABLE, &row).unwrap()],
        ),
        Source::Seed,
    )
    .unwrap();
}

mod adding {
    use super::*;

    #[test]
    fn a_payslip_without_a_pdf_is_stored_empty_and_labelled_with_its_month() {
        let (dir, db) = open();

        let (written, id) = edit::add(&db, dir.path(), 2026, 7, None, NOW).unwrap();

        assert_eq!(written.label, "Add Payslip July 2026");
        assert_eq!(written.tables, vec!["payslips".to_string()]);
        assert_eq!(
            stored(&db, &id),
            PayslipRow {
                id: id.clone(),
                year: 2026,
                month: 7,
                file: None,
                file_hash: None,
                gross: None,
                social: None,
                tax: None,
                net: None,
                payout: None,
                home_office_days: None,
                note: String::new(),
                created_at: NOW,
            }
        );
    }

    #[test]
    fn a_payslip_with_a_pdf_copies_it_under_its_year_and_month_and_stores_the_hash() {
        let (dir, db) = open();
        let bytes = b"%PDF demo payslip";

        let (_, id) = edit::add(&db, dir.path(), 2026, 7, Some(bytes), NOW).unwrap();

        let row = stored(&db, &id);
        assert_eq!(row.file.as_deref(), Some("docs/2026/payslips/2026-07.pdf"));
        assert_eq!(row.file_hash, Some(file_hash(bytes)));
        assert_eq!(
            std::fs::read(dir.path().join("docs/2026/payslips/2026-07.pdf")).unwrap(),
            bytes
        );
    }

    #[test]
    fn single_digit_months_are_zero_padded_in_the_file_name() {
        let (dir, db) = open();

        let (_, id) = edit::add(&db, dir.path(), 2025, 3, Some(b"%PDF"), NOW).unwrap();

        assert_eq!(
            stored(&db, &id).file.as_deref(),
            Some("docs/2025/payslips/2025-03.pdf")
        );
    }

    #[test]
    fn the_label_reads_in_german() {
        let (dir, db) = open();

        let (written, _) = with_lang(Language::De, || {
            edit::add(&db, dir.path(), 2026, 7, None, NOW)
        })
        .unwrap();

        assert_eq!(written.label, "Lohnzettel Juli 2026 hinzufügen");
    }

    #[test]
    fn a_month_that_has_a_payslip_is_refused_and_leaves_one_row() {
        let (dir, db) = open();
        add(&db, &dir, 7);

        let err = edit::add(&db, dir.path(), 2026, 7, None, NOW).unwrap_err();

        assert!(
            matches!(&err, AppError::InvalidInput(m) if m == "There already is a payslip for July 2026"),
            "{err:?}"
        );
        assert_eq!(months_of(&db, 2026), [7]);
    }

    #[test]
    fn a_taken_month_is_refused_in_german_too() {
        let (dir, db) = open();
        add(&db, &dir, 7);

        let err = with_lang(Language::De, || {
            edit::add(&db, dir.path(), 2026, 7, None, NOW)
        })
        .unwrap_err();

        assert!(
            matches!(&err, AppError::InvalidInput(m) if m == "Für Juli 2026 gibt es schon einen Lohnzettel"),
            "{err:?}"
        );
    }

    #[test]
    fn the_same_month_of_another_year_is_free() {
        let (dir, db) = open();
        add(&db, &dir, 7);

        edit::add(&db, dir.path(), 2025, 7, None, NOW).unwrap();

        assert_eq!(
            (months_of(&db, 2025), months_of(&db, 2026)),
            (vec![7], vec![7])
        );
    }

    #[test]
    fn a_month_outside_zero_to_the_annual_payslip_is_refused_without_a_row_or_file() {
        let (dir, db) = open();
        for month in [0, 14, 99] {
            let err = edit::add(&db, dir.path(), 2026, month, Some(b"%PDF"), NOW).unwrap_err();

            assert!(
                matches!(&err, AppError::InvalidInput(m) if *m == format!("{month} isn't a month")),
                "{month}: {err:?}"
            );
        }
        assert_eq!(months_of(&db, 2026), Vec::<u32>::new());
        assert!(!dir.path().join("docs/2026/payslips").exists());
    }

    #[test]
    fn a_closed_year_refuses_a_new_payslip() {
        let (dir, db) = open();
        year_2026(&db, YearState::Closed);

        let err = edit::add(&db, dir.path(), 2026, 7, None, NOW).unwrap_err();

        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
        assert_eq!(months_of(&db, 2026), Vec::<u32>::new());
    }

    #[test]
    fn an_open_year_accepts_a_new_payslip() {
        let (dir, db) = open();
        year_2026(&db, YearState::Open);

        add(&db, &dir, 7);

        assert_eq!(months_of(&db, 2026), [7]);
    }

    #[test]
    fn undoing_an_add_removes_the_payslip_and_redo_brings_it_back() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        db.undo().unwrap().unwrap();
        assert_eq!(months_of(&db, 2026), Vec::<u32>::new());

        db.redo().unwrap().unwrap();
        assert_eq!(stored(&db, &id).month, 7);
    }
}

mod attaching {
    use super::*;

    #[test]
    fn a_pdf_attached_to_a_payslip_without_one_is_copied_and_hashed() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let written = edit::attach(&db, dir.path(), &id, b"%PDF first").unwrap();

        assert_eq!(written.label, "Attach Payslip PDF");
        let row = stored(&db, &id);
        assert_eq!(row.file.as_deref(), Some("docs/2026/payslips/2026-07.pdf"));
        assert_eq!(row.file_hash, Some(file_hash(b"%PDF first")));
    }

    #[test]
    fn a_different_pdf_replaces_the_reference_and_the_old_file_stays() {
        let (dir, db) = open();
        let (_, id) = edit::add(&db, dir.path(), 2026, 7, Some(b"%PDF first"), NOW).unwrap();

        edit::attach(&db, dir.path(), &id, b"%PDF second").unwrap();

        let row = stored(&db, &id);
        assert_eq!(
            row.file.as_deref(),
            Some("docs/2026/payslips/2026-07-2.pdf")
        );
        assert_eq!(row.file_hash, Some(file_hash(b"%PDF second")));
        assert_eq!(
            std::fs::read(dir.path().join("docs/2026/payslips/2026-07.pdf")).unwrap(),
            b"%PDF first"
        );
        assert_eq!(
            std::fs::read(dir.path().join("docs/2026/payslips/2026-07-2.pdf")).unwrap(),
            b"%PDF second"
        );
    }

    #[test]
    fn attaching_the_same_pdf_again_keeps_the_same_path() {
        let (dir, db) = open();
        let (_, id) = edit::add(&db, dir.path(), 2026, 7, Some(b"%PDF first"), NOW).unwrap();

        edit::attach(&db, dir.path(), &id, b"%PDF first").unwrap_or_else(|e| panic!("{e:?}"));

        assert_eq!(
            stored(&db, &id).file.as_deref(),
            Some("docs/2026/payslips/2026-07.pdf")
        );
    }

    #[test]
    fn an_unknown_payslip_is_not_found() {
        let (dir, db) = open();

        let err = edit::attach(&db, dir.path(), "missing", b"%PDF").unwrap_err();

        assert!(matches!(err, AppError::NotFound(_)), "{err:?}");
    }

    #[test]
    fn undoing_an_attach_restores_the_earlier_reference() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        edit::attach(&db, dir.path(), &id, b"%PDF first").unwrap();

        db.undo().unwrap().unwrap();

        let row = stored(&db, &id);
        assert_eq!((row.file, row.file_hash), (None, None));
    }
}

mod editing {
    use super::*;

    #[test]
    fn typed_amounts_become_cents() {
        for (text, expected) in [
            ("1.234,56", 123_456),
            ("1,234.56", 123_456),
            ("€12", 1_200),
            ("12.5", 1_250),
            ("  345 ", 34_500),
            ("0", 0),
            ("-12,50", 1_250),
            ("120.50 + 80", 20_050),
            ("120,50+80", 20_050),
            ("1.234,56 + 0,44 + 10", 124_500),
            (" 10 + 20 + 30 ", 6_000),
        ] {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);

            change(&db, &id, amount(PayslipAmount::Gross, text));

            assert_eq!(stored(&db, &id).gross, Some(expected), "{text}");
        }
    }

    #[test]
    fn each_amount_goes_to_its_own_column() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        let slots: [(PayslipAmount, fn(&PayslipRow) -> Option<i64>); 5] = [
            (PayslipAmount::Gross, |r| r.gross),
            (PayslipAmount::Social, |r| r.social),
            (PayslipAmount::Tax, |r| r.tax),
            (PayslipAmount::Net, |r| r.net),
            (PayslipAmount::Payout, |r| r.payout),
        ];

        for (i, (name, _)) in slots.iter().enumerate() {
            change(&db, &id, amount(*name, &format!("{}", (i + 1) * 100)));
        }

        let row = stored(&db, &id);
        let values: Vec<Option<i64>> = slots.iter().map(|(_, get)| get(&row)).collect();
        assert_eq!(values, [10_000, 20_000, 30_000, 40_000, 50_000].map(Some));
    }

    #[test]
    fn a_blank_amount_clears_the_value() {
        for blank in ["", "   "] {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);
            change(&db, &id, amount(PayslipAmount::Net, "10"));

            change(&db, &id, amount(PayslipAmount::Net, blank));

            assert_eq!(stored(&db, &id).net, None, "{blank:?}");
        }
    }

    #[test]
    fn text_that_is_no_amount_names_the_field_and_changes_nothing() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        let fields = [
            (PayslipAmount::Gross, "payslip.gross"),
            (PayslipAmount::Social, "payslip.social"),
            (PayslipAmount::Tax, "payslip.tax"),
            (PayslipAmount::Net, "payslip.net"),
            (PayslipAmount::Payout, "payslip.payout"),
        ];
        let before = stored(&db, &id);

        for (name, field) in fields {
            for text in ["abc", "1,2,3", "12 EUR", "€"] {
                let err = edit::edit(&db, &id, &amount(name, text)).unwrap_err();

                assert_eq!(invalid_field(err), field, "{field} {text}");
            }
        }

        assert_eq!(stored(&db, &id), before);
    }

    #[test]
    fn a_sum_with_a_part_that_is_no_amount_is_refused_naming_the_sum() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, amount(PayslipAmount::Social, "100"));

        for text in ["10 + abc", "10 + 20 EUR", "abc + 10"] {
            let err = edit::edit(&db, &id, &amount(PayslipAmount::Social, text)).unwrap_err();

            match err {
                AppError::InvalidField { field, message } => {
                    assert_eq!(field, "payslip.social", "{text}");
                    assert_eq!(
                        message, "This isn't an amount or a sum like 120.50 + 80",
                        "{text}"
                    );
                }
                other => panic!("expected an invalid field for {text:?}, got {other:?}"),
            }
        }
        assert_eq!(stored(&db, &id).social, Some(10_000));
    }

    #[test]
    fn the_amount_error_reads_in_german() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let err = with_lang(Language::De, || {
            edit::edit(&db, &id, &amount(PayslipAmount::Tax, "abc"))
        })
        .unwrap_err();

        assert!(
            matches!(&err, AppError::InvalidField { message, .. } if message == "Das ist kein Betrag und keine Summe wie 120,50 + 80"),
            "{err:?}"
        );
    }

    #[test]
    fn the_home_office_days_error_names_the_range_in_both_languages() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let english = edit::edit(&db, &id, &days("32")).unwrap_err();
        let german = with_lang(Language::De, || edit::edit(&db, &id, &days("32"))).unwrap_err();

        assert!(
            matches!(&english, AppError::InvalidField { message, .. } if message == "A whole number from 0 to 31"),
            "{english:?}"
        );
        assert!(
            matches!(&german, AppError::InvalidField { message, .. } if message == "Eine ganze Zahl von 0 bis 31"),
            "{german:?}"
        );
    }

    #[test]
    fn home_office_days_accept_zero_to_31_and_blank_clears() {
        for (text, expected) in [
            ("0", Some(0)),
            ("22", Some(22)),
            (" 31 ", Some(31)),
            ("", None),
            ("  ", None),
        ] {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);
            change(&db, &id, days("5"));

            change(&db, &id, days(text));

            assert_eq!(stored(&db, &id).home_office_days, expected, "{text:?}");
        }
    }

    #[test]
    fn home_office_days_outside_the_range_or_not_whole_are_refused() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        for text in ["32", "367", "-1", "12.5", "abc", "12 days", "1,5"] {
            let err = edit::edit(&db, &id, &days(text)).unwrap_err();

            assert_eq!(invalid_field(err), "payslip.homeOfficeDays", "{text}");
        }
        assert_eq!(stored(&db, &id).home_office_days, None);
    }

    #[test]
    fn a_note_is_trimmed_and_can_be_cleared() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        change(
            &db,
            &id,
            PayslipEdit::Note {
                text: "  Bonus month \n".into(),
            },
        );
        assert_eq!(stored(&db, &id).note, "Bonus month");

        change(&db, &id, PayslipEdit::Note { text: "  ".into() });
        assert_eq!(stored(&db, &id).note, "");
    }

    #[test]
    fn an_edit_that_changes_nothing_returns_none_and_writes_nothing() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, amount(PayslipAmount::Gross, "1.000,00"));
        change(&db, &id, days("12"));
        change(
            &db,
            &id,
            PayslipEdit::Note {
                text: "Bonus".into(),
            },
        );
        let journal: i64 = db
            .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?))
            .unwrap();

        for (name, unchanged) in [
            ("same amount", amount(PayslipAmount::Gross, "1000")),
            ("amount cleared twice", amount(PayslipAmount::Net, "")),
            ("same days", days("12")),
            ("same days with spaces", days(" 12 ")),
            (
                "same note",
                PayslipEdit::Note {
                    text: " Bonus ".into(),
                },
            ),
            ("same period", period(2026, 7)),
        ] {
            assert_eq!(edit::edit(&db, &id, &unchanged).unwrap(), None, "{name}");
        }

        let after: i64 = db
            .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(after, journal);
    }

    #[test]
    fn labels_name_the_changed_field_and_the_payslip() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        for (edit_to_make, expected) in [
            (
                amount(PayslipAmount::Gross, "1"),
                "Change Gross of Payslip July 2026",
            ),
            (days("3"), "Change Home Office Days of Payslip July 2026"),
            (
                PayslipEdit::Note { text: "x".into() },
                "Change Note of Payslip July 2026",
            ),
            (period(2026, 8), "Move Payslip July 2026 to August 2026"),
            (period(2027, 8), "Move Payslip July 2026 to August 2027"),
        ] {
            let written = edit::edit(&db, &id, &edit_to_make).unwrap().unwrap();

            assert_eq!(written.label, expected);
            assert_eq!(written.tables, vec!["payslips".to_string()]);
            let row = stored(&db, &id);
            if (row.year, row.month) != (2026, 7) {
                change(&db, &id, period(2026, 7));
            }
        }
    }

    #[test]
    fn labels_read_in_german() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let labels: Vec<String> = with_lang(Language::De, || {
            [
                amount(PayslipAmount::Gross, "1"),
                days("3"),
                PayslipEdit::Note { text: "x".into() },
                period(2027, 8),
            ]
            .iter()
            .map(|c| edit::edit(&db, &id, c).unwrap().unwrap().label)
            .collect()
        });

        assert_eq!(
            labels,
            [
                "Brutto im Lohnzettel Juli 2026 ändern",
                "Homeoffice-Tage im Lohnzettel Juli 2026 ändern",
                "Notiz im Lohnzettel Juli 2026 ändern",
                "Lohnzettel Juli 2026 auf August 2027 verschieben",
            ]
        );
    }

    #[test]
    fn a_payslip_moves_to_a_free_month_and_keeps_its_values() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, amount(PayslipAmount::Gross, "100"));

        change(&db, &id, period(2026, 8));

        let row = stored(&db, &id);
        assert_eq!((row.year, row.month, row.gross), (2026, 8, Some(10_000)));
        assert_eq!(months_of(&db, 2026), [8]);
    }

    #[test]
    fn a_payslip_moves_to_another_year_in_the_same_month_or_another() {
        let (dir, db) = open();
        let july = add(&db, &dir, 7);
        let august = add(&db, &dir, 8);

        change(&db, &july, period(2027, 7));
        change(&db, &august, period(2025, 12));

        assert_eq!(months_of(&db, 2026), Vec::<u32>::new());
        assert_eq!(months_of(&db, 2027), [7]);
        assert_eq!(months_of(&db, 2025), [12]);
        let row = stored(&db, &august);
        assert_eq!((row.year, row.month), (2025, 12));
    }

    #[test]
    fn a_move_onto_a_taken_month_is_refused() {
        let (dir, db) = open();
        let july = add(&db, &dir, 7);
        add(&db, &dir, 8);

        let err = edit::edit(&db, &july, &period(2026, 8)).unwrap_err();

        assert!(
            matches!(&err, AppError::InvalidInput(m) if m == "There already is a payslip for August 2026"),
            "{err:?}"
        );
        assert_eq!(stored(&db, &july).month, 7);
    }

    #[test]
    fn a_move_onto_a_taken_month_of_another_year_is_refused() {
        let (dir, db) = open();
        let july = add(&db, &dir, 7);
        edit::add(&db, dir.path(), 2027, 8, None, NOW).unwrap();

        let err = edit::edit(&db, &july, &period(2027, 8)).unwrap_err();

        assert!(
            matches!(&err, AppError::InvalidInput(m) if m == "There already is a payslip for August 2027"),
            "{err:?}"
        );
        assert_eq!(
            (stored(&db, &july).year, stored(&db, &july).month),
            (2026, 7)
        );
    }

    #[test]
    fn a_move_to_a_month_outside_one_to_the_annual_payslip_is_refused() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        for month in [0, 14] {
            let err = edit::edit(&db, &id, &period(2027, month)).unwrap_err();

            assert!(matches!(err, AppError::InvalidInput(_)), "{month}: {err:?}");
        }
        let row = stored(&db, &id);
        assert_eq!((row.year, row.month), (2026, 7));
    }

    #[test]
    fn a_move_into_a_closed_year_is_refused() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        year_state(&db, 2027, YearState::Closed);

        let err = edit::edit(&db, &id, &period(2027, 7)).unwrap_err();

        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
        assert_eq!(months_of(&db, 2026), [7]);
        assert_eq!(months_of(&db, 2027), Vec::<u32>::new());
    }

    #[test]
    fn a_move_out_of_a_closed_year_is_refused() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        year_2026(&db, YearState::Closed);

        let err = edit::edit(&db, &id, &period(2027, 7)).unwrap_err();

        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
        assert_eq!(months_of(&db, 2026), [7]);
        assert_eq!(months_of(&db, 2027), Vec::<u32>::new());
    }

    #[test]
    fn an_unknown_payslip_is_not_found() {
        let (_dir, db) = open();

        let err = edit::edit(&db, "missing", &days("3")).unwrap_err();

        assert!(matches!(err, AppError::NotFound(_)), "{err:?}");
    }

    #[test]
    fn a_closed_year_refuses_every_edit() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        year_2026(&db, YearState::Closed);

        for (name, refused) in [
            ("amount", amount(PayslipAmount::Gross, "1")),
            ("days", days("3")),
            ("note", PayslipEdit::Note { text: "x".into() }),
            ("period", period(2026, 8)),
        ] {
            let err = edit::edit(&db, &id, &refused).unwrap_err();

            assert!(matches!(err, AppError::InvalidInput(_)), "{name}: {err:?}");
        }
        assert_eq!(stored(&db, &id).month, 7);
    }

    #[test]
    fn undoing_an_edit_restores_the_earlier_value() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, amount(PayslipAmount::Gross, "100"));
        change(&db, &id, amount(PayslipAmount::Gross, "200"));

        db.undo().unwrap().unwrap();
        assert_eq!(stored(&db, &id).gross, Some(10_000));

        db.redo().unwrap().unwrap();
        assert_eq!(stored(&db, &id).gross, Some(20_000));
    }

    #[test]
    fn undoing_a_move_puts_the_payslip_back_in_its_month_and_year() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, period(2027, 9));

        db.undo().unwrap().unwrap();

        let row = stored(&db, &id);
        assert_eq!((row.year, row.month), (2026, 7));
    }

    #[test]
    fn edits_arrive_from_the_page_as_tagged_camel_case_objects() {
        for (value, expected) in [
            (
                json!({ "field": "amount", "name": "gross", "value": "5" }),
                amount(PayslipAmount::Gross, "5"),
            ),
            (
                json!({ "field": "homeOfficeDays", "value": "3" }),
                days("3"),
            ),
            (
                json!({ "field": "note", "text": "x" }),
                PayslipEdit::Note { text: "x".into() },
            ),
            (
                json!({ "field": "period", "year": 2027, "month": 5 }),
                period(2027, 5),
            ),
        ] {
            assert_eq!(
                serde_json::from_value::<PayslipEdit>(value.clone()).unwrap(),
                expected,
                "{value}"
            );
        }
    }
}

mod deleting {
    use super::*;

    #[test]
    fn a_deleted_payslip_is_gone_but_its_pdf_stays() {
        let (dir, db) = open();
        let (_, id) = edit::add(&db, dir.path(), 2026, 7, Some(b"%PDF demo"), NOW).unwrap();
        let other = add(&db, &dir, 8);

        let written = edit::delete(&db, &id).unwrap();

        assert_eq!(written.label, "Delete Payslip July 2026");
        assert_eq!(written.tables, vec!["payslips".to_string()]);
        assert_eq!(db.read(|c| payslip(c, &id)).unwrap(), None);
        assert_eq!(months_of(&db, 2026), [8]);
        assert!(stored(&db, &other).month == 8);
        assert!(dir.path().join("docs/2026/payslips/2026-07.pdf").exists());
    }

    #[test]
    fn the_label_reads_in_german() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let written = with_lang(Language::De, || edit::delete(&db, &id)).unwrap();

        assert_eq!(written.label, "Lohnzettel Juli 2026 löschen");
    }

    #[test]
    fn an_unknown_payslip_is_not_found() {
        let (_dir, db) = open();

        let err = edit::delete(&db, "missing").unwrap_err();

        assert!(matches!(err, AppError::NotFound(_)), "{err:?}");
    }

    #[test]
    fn a_closed_year_refuses_the_deletion() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        year_2026(&db, YearState::Closed);

        let err = edit::delete(&db, &id).unwrap_err();

        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
        assert_eq!(months_of(&db, 2026), [7]);
    }

    #[test]
    fn undoing_a_delete_brings_the_payslip_back_whole() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, amount(PayslipAmount::Gross, "100"));
        change(&db, &id, days("12"));
        let before = stored(&db, &id);
        edit::delete(&db, &id).unwrap();

        db.undo().unwrap().unwrap();

        assert_eq!(stored(&db, &id), before);
    }
}

mod reading {
    use super::*;

    #[test]
    fn a_years_payslips_come_by_month_whatever_order_they_were_added_in() {
        let (dir, db) = open();
        for month in [9, 2, 5] {
            add(&db, &dir, month);
        }
        edit::add(&db, dir.path(), 2025, 12, None, NOW).unwrap();

        assert_eq!(months_of(&db, 2026), [2, 5, 9]);
        assert_eq!(months_of(&db, 2025), [12]);
        assert_eq!(months_of(&db, 2024), Vec::<u32>::new());
    }

    #[test]
    fn an_unknown_id_is_none() {
        let (_dir, db) = open();

        assert_eq!(db.read(|c| payslip(c, "missing")).unwrap(), None);
    }

    #[test]
    fn the_home_office_days_are_the_sum_of_all_months_with_the_latest_month_that_has_them() {
        let (dir, db) = open();
        for (month, value) in [
            (3, Some("8")),
            (5, None),
            (7, Some("9")),
            (9, None),
            (11, None),
        ] {
            let id = add(&db, &dir, month);
            if let Some(value) = value {
                change(&db, &id, days(value));
            }
        }

        assert_eq!(
            db.read(|c| home_office_days(c, 2026)).unwrap(),
            Some((7, 17))
        );
    }

    #[test]
    fn zero_days_still_count_as_entered() {
        let (dir, db) = open();
        let march = add(&db, &dir, 3);
        change(&db, &march, days("8"));
        let april = add(&db, &dir, 4);
        change(&db, &april, days("0"));

        assert_eq!(
            db.read(|c| home_office_days(c, 2026)).unwrap(),
            Some((4, 8))
        );
    }

    #[test]
    fn the_year_is_complete_only_when_every_month_has_a_payslip_with_days() {
        let (dir, db) = open();
        for month in 1..=11 {
            let id = add(&db, &dir, month);
            change(&db, &id, days("0"));
        }
        let december = add(&db, &dir, 12);

        let before = db.read(|c| home_office(c, 2026)).unwrap().unwrap();
        change(&db, &december, days("5"));
        let after = db.read(|c| home_office(c, 2026)).unwrap().unwrap();

        assert_eq!(
            before,
            HomeOffice {
                days: 0,
                months: (1..=11).collect(),
                annual: false
            }
        );
        assert_eq!(
            (before.complete(), before.first_missing()),
            (false, Some(12))
        );
        assert_eq!(
            (after.days, after.complete(), after.first_missing()),
            (5, true, None)
        );
    }

    #[test]
    fn the_first_missing_month_is_the_earliest_without_days() {
        let (dir, db) = open();
        for month in [2, 3, 5] {
            let id = add(&db, &dir, month);
            change(&db, &id, days("4"));
        }
        let without_days = add(&db, &dir, 1);
        assert_eq!(stored(&db, &without_days).home_office_days, None);

        let office = db.read(|c| home_office(c, 2026)).unwrap().unwrap();

        assert_eq!(
            office,
            HomeOffice {
                days: 12,
                months: vec![2, 3, 5],
                annual: false
            }
        );
        assert_eq!(office.first_missing(), Some(1));
    }

    #[test]
    fn no_home_office_without_days_in_the_year() {
        let (dir, db) = open();
        add(&db, &dir, 3);

        assert_eq!(db.read(|c| home_office(c, 2026)).unwrap(), None);
        assert_eq!(db.read(|c| home_office(c, 2025)).unwrap(), None);
    }

    #[test]
    fn no_days_anywhere_or_in_another_year_is_none() {
        let (dir, db) = open();
        add(&db, &dir, 3);
        let other_year = edit::add(&db, dir.path(), 2025, 12, None, NOW).unwrap().1;
        change(&db, &other_year, days("20"));

        assert_eq!(db.read(|c| home_office_days(c, 2026)).unwrap(), None);
        assert_eq!(
            db.read(|c| home_office_days(c, 2025)).unwrap(),
            Some((12, 20))
        );
        assert_eq!(db.read(|c| home_office_days(c, 2024)).unwrap(), None);
    }

    #[test]
    fn deleting_the_latest_payslip_takes_its_days_out_of_the_sum() {
        let (dir, db) = open();
        let june = add(&db, &dir, 6);
        change(&db, &june, days("8"));
        let july = add(&db, &dir, 7);
        change(&db, &july, days("9"));

        edit::delete(&db, &july).unwrap();

        assert_eq!(
            db.read(|c| home_office_days(c, 2026)).unwrap(),
            Some((6, 8))
        );
    }

    #[test]
    fn the_days_through_a_month_sum_the_months_up_to_and_including_it() {
        let (dir, db) = open();
        for (month, value) in [(2, "8"), (3, ""), (4, "9"), (6, "7")] {
            let id = add(&db, &dir, month);
            if !value.is_empty() {
                change(&db, &id, days(value));
            }
        }
        let other_year = edit::add(&db, dir.path(), 2025, 1, None, NOW).unwrap().1;
        change(&db, &other_year, days("5"));

        let through = |month| {
            db.read(|c| home_office_days_through(c, 2026, month))
                .unwrap()
        };

        assert_eq!(
            [1, 2, 3, 4, 5, 6, 12].map(through),
            [
                None,
                Some(8),
                Some(8),
                Some(17),
                Some(17),
                Some(24),
                Some(24)
            ]
        );
    }
}

mod guessing {
    use super::*;

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn the_month_and_year_are_read_from_a_heading() {
        for (line, expected) in [
            ("Lohnset Juli 2025", (2025, 7)),
            ("Payslip March 2026", (2026, 3)),
            ("Gehaltsabrechnung für Dezember 2025", (2025, 12)),
            ("Lohnzettel Jänner 2026", (2026, 1)),
            ("Lohnzettel Januar 2026", (2026, 1)),
            ("January 2026", (2026, 1)),
            ("Februar 2024", (2024, 2)),
            ("März 2026", (2026, 3)),
            ("April 2026", (2026, 4)),
            ("Mai 2026", (2026, 5)),
            ("May 2026", (2026, 5)),
            ("Juni 2026", (2026, 6)),
            ("August 2026", (2026, 8)),
            ("September 2026", (2026, 9)),
            ("October 2026", (2026, 10)),
            ("Oktober 2026", (2026, 10)),
            ("November 2026", (2026, 11)),
            ("JULI 2025", (2025, 7)),
            ("juli 2025", (2025, 7)),
            ("Abrechnung (Juli 2025):", (2025, 7)),
            ("Juli 2025, Seite 1", (2025, 7)),
        ] {
            assert_eq!(guess::month(&lines(&[line])), Some(expected), "{line}");
        }
    }

    #[test]
    fn the_first_matching_line_wins() {
        let text = lines(&[
            "Firma Beispiel GmbH",
            "Lohnset Juli 2025",
            "Lohnset August 2025",
        ]);

        assert_eq!(guess::month(&text), Some((2025, 7)));
    }

    #[test]
    fn the_heading_must_sit_in_the_first_twelve_lines() {
        let mut text = vec!["Zeile".to_string(); 11];
        text.push("Lohnset Juli 2025".into());
        assert_eq!(guess::month(&text), Some((2025, 7)));

        let mut text = vec!["Zeile".to_string(); 12];
        text.push("Lohnset Juli 2025".into());
        assert_eq!(guess::month(&text), None);
    }

    #[test]
    fn text_without_a_month_and_year_pair_gives_nothing() {
        for (name, text) in [
            ("nothing", lines(&[])),
            ("empty line", lines(&[""])),
            ("month only", lines(&["Lohnset Juli"])),
            ("year only", lines(&["Lohnset 2025"])),
            ("year before month", lines(&["2025 Juli"])),
            ("month apart from year", lines(&["Juli bis 2025"])),
            ("abbreviation", lines(&["Jul 2025"])),
            ("year too early", lines(&["Juli 1800"])),
            ("year too late", lines(&["Juli 2300"])),
            ("no number", lines(&["Juli abc"])),
            ("unrelated", lines(&["Brutto 3.000,00", "Netto 2.100,00"])),
        ] {
            assert_eq!(guess::month(&text), None, "{name}");
        }
    }

    #[test]
    fn a_lohnzettel_naming_l16_and_a_period_ending_on_december_31_is_the_annual_payslip_of_that_year()
     {
        for (name, text) in [
            (
                "one line",
                lines(&["vom bis 01.01.2025 31.12.2025 Steuer-Nr: 00 000/0000 L16-Art: 1"]),
            ),
            (
                "two lines",
                lines(&[
                    "Lohnzettel L16",
                    "Beispiel GmbH",
                    "für das Jahr vom 01.01.2025 bis 31.12.2025",
                ]),
            ),
            ("trailing comma", lines(&["L16 bis 31.12.2025, Seite 1"])),
            (
                "the annual payslip wins over a month heading",
                lines(&["Lohnset Juli 2025", "L16 vom 01.01.2025 bis 31.12.2025"]),
            ),
        ] {
            assert_eq!(guess::month(&text), Some((2025, 13)), "{name}");
        }
    }

    #[test]
    fn l16_without_a_year_end_date_falls_back_to_the_month_name() {
        for (name, text, expected) in [
            (
                "month heading",
                lines(&["Lohnzettel L16", "Lohnset Juli 2025"]),
                Some((2025, 7)),
            ),
            (
                "period ends mid year",
                lines(&["L16 vom 01.01.2025 bis 30.06.2025"]),
                None,
            ),
            ("no date at all", lines(&["Lohnzettel L16"]), None),
            ("year out of range", lines(&["L16 bis 31.12.1800"]), None),
        ] {
            assert_eq!(guess::month(&text), expected, "{name}");
        }
    }

    #[test]
    fn a_year_end_date_without_l16_is_not_an_annual_payslip() {
        let text = lines(&["Kontoauszug bis 31.12.2025"]);

        assert_eq!(guess::month(&text), None);
    }

    #[test]
    fn l16_and_its_date_must_both_sit_in_the_first_twelve_lines() {
        let mut text = vec!["Zeile".to_string(); 12];
        text.push("L16 bis 31.12.2025".into());
        assert_eq!(guess::month(&text), None);

        let mut text = vec!["Zeile".to_string(); 11];
        text.push("L16 bis 31.12.2025".into());
        assert_eq!(guess::month(&text), Some((2025, 13)));
    }
}

mod views {
    use super::*;

    fn fill(db: &Db, id: &str, values: [&str; 5]) {
        for (name, value) in [
            PayslipAmount::Gross,
            PayslipAmount::Social,
            PayslipAmount::Tax,
            PayslipAmount::Net,
            PayslipAmount::Payout,
        ]
        .into_iter()
        .zip(values)
        {
            if !value.is_empty() {
                change(db, id, amount(name, value));
            }
        }
    }

    #[test]
    fn a_year_still_to_come_without_an_annual_payslip_lists_twelve_months_in_order() {
        let (_dir, db) = open();

        let year = view::year_view(&db, 2999, DOT).unwrap();

        let months: Vec<(u32, &str)> = year
            .months
            .iter()
            .map(|m| (m.month, m.name.as_str()))
            .collect();
        assert_eq!(
            months,
            [
                (1, "January"),
                (2, "February"),
                (3, "March"),
                (4, "April"),
                (5, "May"),
                (6, "June"),
                (7, "July"),
                (8, "August"),
                (9, "September"),
                (10, "October"),
                (11, "November"),
                (12, "December"),
            ]
        );
        assert!(
            year.months
                .iter()
                .all(|m| m.id.is_none() && m.payout.is_none() && !m.has_pdf)
        );
    }

    #[test]
    fn a_month_with_a_payslip_shows_its_id_payout_and_pdf() {
        let (dir, db) = open();
        let (_, march) = edit::add(&db, dir.path(), 2026, 3, Some(b"%PDF demo"), NOW).unwrap();
        let july = add(&db, &dir, 7);
        fill(&db, &march, ["3000", "500", "400", "2100", "2345.60"]);
        let august = add(&db, &dir, 8);

        let year = view::year_view(&db, 2026, DOT).unwrap();
        let comma = view::year_view(&db, 2026, COMMA).unwrap();

        let shown: Vec<(u32, Option<&str>, Option<&str>, bool)> = year
            .months
            .iter()
            .filter(|m| m.id.is_some())
            .map(|m| (m.month, m.id.as_deref(), m.payout.as_deref(), m.has_pdf))
            .collect();
        assert_eq!(
            shown,
            [
                (3, Some(march.as_str()), Some("€2,345.60"), true),
                (7, Some(july.as_str()), None, false),
                (8, Some(august.as_str()), None, false),
            ]
        );
        assert_eq!(comma.months[2].payout.as_deref(), Some("€2.345,60"));
    }

    #[test]
    fn totals_sum_the_typed_values_and_leave_out_the_payout() {
        let (dir, db) = open();
        let march = add(&db, &dir, 3);
        let july = add(&db, &dir, 7);
        add(&db, &dir, 9);
        fill(&db, &march, ["3000", "500", "400", "2100", "2100"]);
        fill(&db, &july, ["3200.50", "", "450", "2300", "2300"]);

        let year = view::year_view(&db, 2026, DOT).unwrap();

        let totals: Vec<(&str, &str)> = year
            .totals
            .iter()
            .map(|t| (t.label.as_str(), t.value.as_str()))
            .collect();
        assert_eq!(
            totals,
            [
                ("Gross", "€6,200.50"),
                ("Social insurance", "€500.00"),
                ("Income tax", "€850.00"),
                ("Net", "€4,400.00"),
            ]
        );
    }

    #[test]
    fn totals_of_an_empty_year_are_zero_and_use_the_number_format() {
        let (_dir, db) = open();

        let year = view::year_view(&db, 2026, COMMA).unwrap();

        assert_eq!(year.totals.len(), 4);
        assert!(year.totals.iter().all(|t| t.value == "€0,00"));
        assert_eq!(year.home_office_days, None);
    }

    #[test]
    fn totals_of_a_year_ignore_the_payslips_of_other_years() {
        let (dir, db) = open();
        let id = add(&db, &dir, 3);
        fill(&db, &id, ["1000", "", "", "", ""]);
        let other = edit::add(&db, dir.path(), 2025, 3, None, NOW).unwrap().1;
        fill(&db, &other, ["9999", "", "", "", ""]);

        let year = view::year_view(&db, 2026, DOT).unwrap();

        assert_eq!(year.totals[0].value, "€1,000.00");
    }

    #[test]
    fn the_home_office_text_names_the_summed_days_and_the_latest_month_with_days() {
        let (dir, db) = open();
        for (month, value) in [(5, "20"), (6, "30"), (7, "")] {
            let id = add(&db, &dir, month);
            if !value.is_empty() {
                change(&db, &id, days(value));
            }
        }
        add(&db, &dir, 8);

        let english = view::year_view(&db, 2026, DOT).unwrap();
        let german = with_lang(Language::De, || view::year_view(&db, 2026, DOT)).unwrap();

        assert_eq!(
            english.home_office_days.as_deref(),
            Some("50 days · as of June")
        );
        assert_eq!(
            german.home_office_days.as_deref(),
            Some("50 Tage · Stand Juni")
        );
    }

    #[test]
    fn the_count_says_how_many_of_twelve_months_have_a_payslip() {
        let (dir, db) = open();
        let empty = view::year_view(&db, 2026, DOT).unwrap().count;
        for month in 1..=10 {
            add(&db, &dir, month);
        }

        let english = view::year_view(&db, 2026, DOT).unwrap().count;
        let german = with_lang(Language::De, || view::year_view(&db, 2026, DOT))
            .unwrap()
            .count;

        assert_eq!(empty, "0 of 12 payslips");
        assert_eq!(english, "10 of 12 payslips");
        assert_eq!(german, "10 von 12 Lohnzetteln");
    }

    #[test]
    fn the_list_holds_every_year_with_a_payslip_or_an_open_tax_year_newest_first() {
        let (dir, db) = open();
        add(&db, &dir, 3);
        edit::add(&db, dir.path(), 2024, 5, None, NOW).unwrap();
        edit::add(&db, dir.path(), 2026, 4, None, NOW).unwrap();
        year_state(&db, 2025, YearState::Closed);
        year_state(&db, 2026, YearState::Open);
        year_state(&db, 2023, YearState::Open);

        let years = view::list(&db, "", DOT).unwrap();

        assert_eq!(
            years
                .iter()
                .map(|y| (y.year, y.open, y.count.as_str()))
                .collect::<Vec<_>>(),
            [
                (2026, true, "2 of 12 payslips"),
                (2024, false, "1 of 12 payslips"),
                (2023, true, "0 of 12 payslips"),
            ]
        );
    }

    #[test]
    fn a_past_year_in_the_list_is_its_year_view_with_the_months_newest_first() {
        let (dir, db) = open();
        let id = edit::add(&db, dir.path(), 2020, 7, None, NOW).unwrap().1;
        fill(&db, &id, ["1000", "", "", "", "800"]);
        year_state(&db, 2020, YearState::Open);

        let years = view::list(&db, "", COMMA).unwrap();

        let mut expected = view::year_view(&db, 2020, COMMA).unwrap();
        expected.months.reverse();
        assert_eq!(years, vec![expected]);
    }

    #[test]
    fn a_past_year_lists_the_annual_payslip_first_then_december_down_to_january() {
        let (dir, db) = open();
        let l16 = edit::add(&db, dir.path(), 2020, 13, None, NOW).unwrap().1;
        let march = edit::add(&db, dir.path(), 2020, 3, None, NOW).unwrap().1;

        let years = view::list(&db, "", DOT).unwrap();

        assert_eq!(years.len(), 1);
        let months = &years[0].months;
        assert_eq!(
            months.iter().map(|m| m.month).collect::<Vec<_>>(),
            (1..=13).rev().collect::<Vec<u32>>()
        );
        assert_eq!(months[0].id.as_deref(), Some(l16.as_str()));
        assert_eq!(months[10].id.as_deref(), Some(march.as_str()));
    }

    #[test]
    fn the_current_year_lists_no_missing_month_after_the_current_month() {
        use chrono::Datelike;
        let today = chrono::Local::now().date_naive();
        let (year, month) = (today.year(), today.month());
        let (_dir, db) = open();
        year_state(&db, year, YearState::Open);

        let years = view::list(&db, "", DOT).unwrap();

        assert_eq!(years.len(), 1);
        assert_eq!(
            years[0].months.iter().map(|m| m.month).collect::<Vec<_>>(),
            (1..=month).rev().collect::<Vec<u32>>()
        );
    }

    #[test]
    fn the_current_year_still_lists_a_later_month_that_has_a_payslip() {
        use chrono::Datelike;
        let today = chrono::Local::now().date_naive();
        let (year, month) = (today.year(), today.month());
        let (dir, db) = open();
        let later = edit::add(&db, dir.path(), year, 12, None, NOW).unwrap().1;
        year_state(&db, year, YearState::Open);

        let years = view::list(&db, "", DOT).unwrap();

        let shown: Vec<u32> = years[0].months.iter().map(|m| m.month).collect();
        let mut expected: Vec<u32> = (1..=month).rev().collect();
        if month < 12 {
            expected.insert(0, 12);
        }
        assert_eq!(shown, expected);
        assert_eq!(years[0].months[0].id.as_deref(), Some(later.as_str()));
    }

    #[test]
    fn a_future_open_year_without_payslips_is_left_out_of_the_list() {
        let (_dir, db) = open();
        year_state(&db, 2999, YearState::Open);

        assert_eq!(view::list(&db, "", DOT).unwrap(), vec![]);
        assert_eq!(
            view::year_view(&db, 2999, DOT).unwrap().months.len(),
            12,
            "the year view still holds every month"
        );
    }

    #[test]
    fn the_year_view_lists_every_month_oldest_first_with_the_annual_payslip_last() {
        let (dir, db) = open();
        edit::add(&db, dir.path(), 2020, 13, None, NOW).unwrap();
        edit::add(&db, dir.path(), 2020, 3, None, NOW).unwrap();

        let shown: Vec<u32> = view::year_view(&db, 2020, DOT)
            .unwrap()
            .months
            .iter()
            .map(|m| m.month)
            .collect();
        assert_eq!(shown, (1..=13).collect::<Vec<u32>>());
    }

    #[test]
    fn without_payslips_or_open_years_the_list_is_empty() {
        let (_dir, db) = open();
        year_state(&db, 2025, YearState::Closed);

        assert_eq!(view::list(&db, "", DOT).unwrap(), vec![]);
    }

    fn searchable_years() -> (TempDir, Db) {
        let (dir, db) = open();
        let id = edit::add(&db, dir.path(), 2020, 7, None, NOW).unwrap().1;
        fill(&db, &id, ["", "", "", "", "1234"]);
        year_state(&db, 2019, YearState::Open);
        year_state(&db, 2020, YearState::Open);
        (dir, db)
    }

    fn found(db: &Db, query: &str) -> Vec<(i32, Vec<u32>)> {
        view::list(db, query, DOT)
            .unwrap()
            .into_iter()
            .map(|y| (y.year, y.months.iter().map(|m| m.month).collect()))
            .collect()
    }

    #[test]
    fn a_blank_query_keeps_every_year_with_all_its_months() {
        let (_dir, db) = searchable_years();

        for query in ["", "   ", "\t\n"] {
            let years = view::list(&db, query, DOT).unwrap();

            assert_eq!(
                years.iter().map(|y| y.year).collect::<Vec<_>>(),
                [2020, 2019],
                "{query:?}"
            );
            assert!(years.iter().all(|y| y.months.len() == 13), "{query:?}");
        }
    }

    #[test]
    fn a_month_name_fragment_keeps_that_month_of_every_year_even_without_a_payslip() {
        let (_dir, db) = searchable_years();

        assert_eq!(found(&db, "jan"), [(2020, vec![1]), (2019, vec![1])]);
    }

    #[test]
    fn a_year_keeps_only_that_year_with_all_its_months_newest_first() {
        let (_dir, db) = searchable_years();

        assert_eq!(
            found(&db, "2019"),
            [(2019, (1..=13).rev().collect::<Vec<u32>>())]
        );
    }

    #[test]
    fn every_word_of_the_query_must_match() {
        let (_dir, db) = searchable_years();

        assert_eq!(found(&db, "2019 jan"), [(2019, vec![1])]);
    }

    #[test]
    fn matching_ignores_case() {
        let (_dir, db) = searchable_years();

        assert_eq!(found(&db, "JAN"), found(&db, "jan"));
        assert_eq!(found(&db, "2019 JaN"), [(2019, vec![1])]);
    }

    #[test]
    fn a_query_that_matches_nothing_gives_an_empty_list() {
        let (_dir, db) = searchable_years();

        assert_eq!(view::list(&db, "nonsense", DOT).unwrap(), vec![]);
        assert_eq!(view::list(&db, "2019 july 2020", DOT).unwrap(), vec![]);
    }

    #[test]
    fn a_payout_fragment_keeps_the_month_with_that_payout() {
        let (_dir, db) = searchable_years();

        assert_eq!(found(&db, "1,234"), [(2020, vec![7])]);
    }

    #[test]
    fn month_names_in_the_query_follow_the_ui_language() {
        let (_dir, db) = searchable_years();

        let german = with_lang(Language::De, || view::list(&db, "märz", DOT)).unwrap();

        assert_eq!(
            german
                .iter()
                .map(|y| (y.year, y.months.len()))
                .collect::<Vec<_>>(),
            [(2020, 1), (2019, 1)]
        );
        assert_eq!(found(&db, "märz"), vec![]);
    }

    #[test]
    fn a_query_without_the_accent_finds_the_month_that_has_it() {
        let (_dir, db) = searchable_years();

        for query in ["marz", "MÄRZ", "mÄrz"] {
            let german = with_lang(Language::De, || view::list(&db, query, DOT)).unwrap();

            assert_eq!(
                german
                    .iter()
                    .map(|y| (y.year, y.months.len()))
                    .collect::<Vec<_>>(),
                [(2020, 1), (2019, 1)],
                "{query}"
            );
        }
    }

    #[test]
    fn the_form_lists_the_twelve_month_names_and_the_annual_payslip_for_the_picker() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let english = form_view::payslip_view(&db, &id, DOT).unwrap().month_names;
        let german = with_lang(Language::De, || form_view::payslip_view(&db, &id, DOT))
            .unwrap()
            .month_names;

        assert_eq!(
            english,
            [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
                "Annual payslip (L16)"
            ]
        );
        assert_eq!(german.len(), 13);
        assert_eq!(german[0], "Januar");
        assert_eq!(german[2], "März");
        assert_eq!(german[12], "Jahreslohnzettel (L16)");
    }

    #[test]
    fn the_year_is_open_only_with_an_open_tax_year_row() {
        let (_dir, db) = open();
        assert!(!view::year_view(&db, 2026, DOT).unwrap().open);

        year_2026(&db, YearState::Open);
        assert!(view::year_view(&db, 2026, DOT).unwrap().open);
    }

    #[test]
    fn a_closed_year_is_not_open() {
        let (_dir, db) = open();
        year_2026(&db, YearState::Closed);

        assert!(!view::year_view(&db, 2026, DOT).unwrap().open);
    }

    #[test]
    fn the_year_travels_with_camel_case_field_names() {
        let (dir, db) = open();
        let id = add(&db, &dir, 1);
        change(&db, &id, days("3"));

        let value = serde_json::to_value(view::year_view(&db, 2026, DOT).unwrap()).unwrap();

        let keys = |v: &serde_json::Value| -> Vec<String> {
            let mut keys: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
            keys.sort_unstable();
            keys
        };
        assert_eq!(
            keys(&value),
            [
                "count",
                "homeOfficeDays",
                "months",
                "open",
                "totals",
                "year"
            ]
        );
        assert_eq!(value["count"], json!("1 of 12 payslips"));
        assert_eq!(
            keys(&value["months"][0]),
            [
                "bank", "bankNote", "hasPdf", "id", "month", "name", "payout"
            ]
        );
        assert_eq!(
            keys(&value["totals"][0]),
            ["check", "checkNote", "label", "value"]
        );
        assert_eq!(value["months"][1]["id"], json!(null));
    }

    #[test]
    fn the_form_shows_every_amount_in_the_number_format() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        fill(&db, &id, ["1234.56", "200", "300", "700,5", "1000"]);

        let dot = form_view::payslip_view(&db, &id, DOT).unwrap();
        let comma = form_view::payslip_view(&db, &id, COMMA).unwrap();

        let values = |v: &form_view::PayslipView| -> Vec<(PayslipAmount, String)> {
            v.amounts
                .iter()
                .map(|a| (a.name, a.value.clone()))
                .collect()
        };
        assert_eq!(
            values(&dot),
            [
                (PayslipAmount::Gross, "1,234.56".to_string()),
                (PayslipAmount::Social, "200.00".to_string()),
                (PayslipAmount::Tax, "300.00".to_string()),
                (PayslipAmount::Net, "700.50".to_string()),
                (PayslipAmount::Payout, "1,000.00".to_string()),
            ]
        );
        assert_eq!(comma.amounts[0].value, "1.234,56");
        assert_eq!(comma.amounts[3].value, "700,50");
    }

    #[test]
    fn untyped_values_show_as_empty_strings() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let form = form_view::payslip_view(&db, &id, DOT).unwrap();

        assert!(form.amounts.iter().all(|a| a.value.is_empty()));
        assert_eq!(
            (form.home_office_days.as_str(), form.note.as_str()),
            ("", "")
        );
        assert_eq!(form.pdf, None);
    }

    #[test]
    fn attaching_a_pdf_gives_the_form_its_hash_and_replacing_it_changes_the_hash() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        edit::attach(&db, dir.path(), &id, b"%PDF first").unwrap();
        let first = form_view::payslip_view(&db, &id, DOT).unwrap().pdf;
        edit::attach(&db, dir.path(), &id, b"%PDF second").unwrap();
        let second = form_view::payslip_view(&db, &id, DOT).unwrap().pdf;

        assert_eq!(first, Some(file_hash(b"%PDF first")));
        assert_eq!(second, Some(file_hash(b"%PDF second")));
        assert_ne!(first, second);
    }

    #[test]
    fn a_cleared_amount_shows_empty_again_while_zero_shows_as_zero() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        change(&db, &id, amount(PayslipAmount::Gross, "0"));
        change(&db, &id, amount(PayslipAmount::Net, "10"));
        change(&db, &id, amount(PayslipAmount::Net, ""));

        let form = form_view::payslip_view(&db, &id, DOT).unwrap();

        assert_eq!(form.amounts[0].value, "0.00");
        assert_eq!(form.amounts[3].value, "");
    }

    #[test]
    fn the_form_carries_title_days_note_pdf_and_state() {
        let (dir, db) = open();
        let (_, id) = edit::add(&db, dir.path(), 2026, 7, Some(b"%PDF demo"), NOW).unwrap();
        change(&db, &id, days("22"));
        change(
            &db,
            &id,
            PayslipEdit::Note {
                text: "Bonus".into(),
            },
        );
        year_2026(&db, YearState::Open);

        let form = form_view::payslip_view(&db, &id, DOT).unwrap();

        assert_eq!(
            (
                form.id.as_str(),
                form.year,
                form.month,
                form.title.as_str(),
                form.open,
                form.pdf.is_some(),
                form.home_office_days.as_str(),
                form.note.as_str(),
            ),
            (
                id.as_str(),
                2026,
                7,
                "Payslip July 2026",
                true,
                true,
                "22",
                "Bonus"
            )
        );
    }

    #[test]
    fn the_title_labels_and_hints_read_in_german() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let form = with_lang(Language::De, || form_view::payslip_view(&db, &id, DOT)).unwrap();

        assert_eq!(form.title, "Lohnzettel Juli 2026");
        let labels: Vec<&str> = form.amounts.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Brutto",
                "Sozialversicherung",
                "Lohnsteuer",
                "Netto",
                "Auszahlung"
            ]
        );
        let hints: Vec<&str> = form.amounts.iter().map(|a| a.hint.as_str()).collect();
        assert_eq!(
            hints,
            [
                "",
                "„SV Beitrag lfd“ + „SV Beitrag SZ“; tipp beide mit + dazwischen",
                "„LSt Beitrag lfd“ + „LSt Beitrag SZ“; tipp beide mit + dazwischen",
                "",
                "Der Betrag auf dem Kontoauszug"
            ]
        );
    }

    #[test]
    fn the_english_labels_and_hints_say_where_the_value_is_printed() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let form = form_view::payslip_view(&db, &id, DOT).unwrap();

        let fields: Vec<(&str, &str)> = form
            .amounts
            .iter()
            .map(|a| (a.label.as_str(), a.hint.as_str()))
            .collect();
        assert_eq!(
            fields,
            [
                ("Gross", "“Brutto”"),
                (
                    "Social insurance",
                    "“SV Beitrag lfd” + “SV Beitrag SZ”; type both with + between"
                ),
                (
                    "Income tax",
                    "“LSt Beitrag lfd” + “LSt Beitrag SZ”; type both with + between"
                ),
                ("Net", "“Netto”"),
                ("Payout", "“Auszahlung”, the amount on your bank statement"),
            ]
        );
    }

    #[test]
    fn the_home_office_hint_counts_the_year_so_far_including_the_month() {
        let (dir, db) = open();
        let mut ids = Vec::new();
        for (month, value) in [(3, "8"), (4, ""), (5, "9"), (6, "")] {
            let id = add(&db, &dir, month);
            if !value.is_empty() {
                change(&db, &id, days(value));
            }
            ids.push(id);
        }

        let hints: Vec<String> = ids
            .iter()
            .map(|id| {
                form_view::payslip_view(&db, id, DOT)
                    .unwrap()
                    .home_office_hint
            })
            .collect();
        let german = with_lang(Language::De, || form_view::payslip_view(&db, &ids[2], DOT))
            .unwrap()
            .home_office_hint;

        assert_eq!(
            hints,
            [
                "“Homeoffice-Tage” among the pay; 8 in the year so far",
                "“Homeoffice-Tage” among the pay; 8 in the year so far",
                "“Homeoffice-Tage” among the pay; 17 in the year so far",
                "“Homeoffice-Tage” among the pay; 17 in the year so far",
            ]
        );
        assert_eq!(
            german,
            "„Homeoffice-Tage“ bei den Bezügen; 17 im Jahr bis hier"
        );
    }

    #[test]
    fn the_home_office_hint_without_days_up_to_the_month_says_it_is_not_the_payslips_sum() {
        let (dir, db) = open();
        let early = add(&db, &dir, 2);
        let later = add(&db, &dir, 6);
        change(&db, &later, days("9"));

        let english = form_view::payslip_view(&db, &early, DOT).unwrap();
        let german = with_lang(Language::De, || form_view::payslip_view(&db, &early, DOT)).unwrap();

        assert_eq!(
            english.home_office_hint,
            "“Homeoffice-Tage” among the pay, this month only"
        );
        assert_eq!(
            german.home_office_hint,
            "„Homeoffice-Tage“ bei den Bezügen, nur dieser Monat"
        );
    }

    #[test]
    fn an_unknown_payslip_has_no_form() {
        let (_dir, db) = open();

        let err = form_view::payslip_view(&db, "missing", DOT).unwrap_err();

        assert!(matches!(err, AppError::NotFound(_)), "{err:?}");
    }

    fn placeholders(db: &Db, id: &str) -> Vec<String> {
        form_view::payslip_view(db, id, DOT)
            .unwrap()
            .amounts
            .into_iter()
            .map(|a| a.placeholder)
            .collect()
    }

    fn placeholder_of(db: &Db, id: &str, name: PayslipAmount) -> String {
        form_view::payslip_view(db, id, DOT)
            .unwrap()
            .amounts
            .into_iter()
            .find(|a| a.name == name)
            .unwrap()
            .placeholder
    }

    #[test]
    fn an_empty_net_field_suggests_gross_minus_social_insurance_and_tax() {
        for (values, expected) in [
            (["3000", "500", "400", "", ""], "2,100.00"),
            (["3000", "", "400", "", ""], "2,600.00"),
            (["3000", "500", "", "", ""], "2,500.00"),
            (["3000", "", "", "", ""], "3,000.00"),
            (["0", "", "", "", ""], "0.00"),
            (["", "500", "400", "", ""], ""),
            (["", "", "", "", ""], ""),
        ] {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);
            fill(&db, &id, values);

            assert_eq!(
                placeholder_of(&db, &id, PayslipAmount::Net),
                expected,
                "{values:?}"
            );
        }
    }

    #[test]
    fn the_net_suggestion_follows_the_number_format() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        fill(&db, &id, ["3000", "500", "400", "", ""]);

        let form = form_view::payslip_view(&db, &id, COMMA).unwrap();

        assert_eq!(form.amounts[3].placeholder, "2.100,00");
    }

    #[test]
    fn an_empty_payout_field_suggests_the_typed_net_else_the_computed_net() {
        for (values, expected) in [
            (["3000", "500", "400", "1900", ""], "1,900.00"),
            (["3000", "500", "400", "", ""], "2,100.00"),
            (["", "", "", "1900", ""], "1,900.00"),
            (["", "500", "400", "", ""], ""),
            (["", "", "", "", ""], ""),
        ] {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);
            fill(&db, &id, values);

            assert_eq!(
                placeholder_of(&db, &id, PayslipAmount::Payout),
                expected,
                "{values:?}"
            );
        }
    }

    #[test]
    fn a_typed_net_or_payout_has_no_placeholder() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        fill(&db, &id, ["3000", "500", "400", "2000", "1900"]);

        assert_eq!(placeholder_of(&db, &id, PayslipAmount::Net), "");
        assert_eq!(placeholder_of(&db, &id, PayslipAmount::Payout), "");
    }

    #[test]
    fn a_typed_zero_net_has_no_placeholder() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        fill(&db, &id, ["3000", "500", "400", "0", ""]);

        assert_eq!(placeholder_of(&db, &id, PayslipAmount::Net), "");
        assert_eq!(placeholder_of(&db, &id, PayslipAmount::Payout), "0.00");
    }

    #[test]
    fn gross_social_and_tax_never_have_a_placeholder() {
        let (dir, db) = open();
        let empty = add(&db, &dir, 6);
        let filled = add(&db, &dir, 7);
        fill(&db, &filled, ["3000", "500", "400", "", ""]);

        for id in [&empty, &filled] {
            let all = placeholders(&db, id);

            assert_eq!(all[..3], ["", "", ""], "{id}");
        }
        assert_eq!(placeholders(&db, &filled)[3..5], ["2,100.00", "2,100.00"]);
    }

    #[test]
    fn a_month_without_a_typed_payout_shows_the_default_payout() {
        let (dir, db) = open();
        let from_net = add(&db, &dir, 3);
        fill(&db, &from_net, ["3000", "500", "400", "2000", ""]);
        let from_gross = add(&db, &dir, 4);
        fill(&db, &from_gross, ["3000", "500", "400", "", ""]);
        let typed = add(&db, &dir, 5);
        fill(&db, &typed, ["3000", "500", "400", "2000", "1900"]);
        let nothing = add(&db, &dir, 6);
        fill(&db, &nothing, ["", "500", "400", "", ""]);

        let year = view::year_view(&db, 2026, DOT).unwrap();

        let payouts: Vec<Option<&str>> = year.months[2..6]
            .iter()
            .map(|m| m.payout.as_deref())
            .collect();
        assert_eq!(
            payouts,
            [
                Some("€2,000.00"),
                Some("€2,100.00"),
                Some("€1,900.00"),
                None
            ]
        );
    }

    #[test]
    fn the_net_total_counts_the_default_net_of_months_without_a_typed_net() {
        let (dir, db) = open();
        let typed = add(&db, &dir, 3);
        fill(&db, &typed, ["3000", "500", "400", "1000", ""]);
        let computed = add(&db, &dir, 4);
        fill(&db, &computed, ["3000", "500", "400", "", ""]);
        let unknown = add(&db, &dir, 5);
        fill(&db, &unknown, ["", "500", "400", "", ""]);

        let year = view::year_view(&db, 2026, DOT).unwrap();

        let totals: Vec<(&str, &str)> = year
            .totals
            .iter()
            .map(|t| (t.label.as_str(), t.value.as_str()))
            .collect();
        assert_eq!(
            totals,
            [
                ("Gross", "€6,000.00"),
                ("Social insurance", "€1,500.00"),
                ("Income tax", "€1,200.00"),
                ("Net", "€3,100.00"),
            ]
        );
    }

    #[test]
    fn the_list_search_matches_the_default_payout_text() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        fill(&db, &id, ["3000", "500", "400", "", ""]);
        year_state(&db, 2026, YearState::Open);

        assert_eq!(found(&db, "2,100"), [(2026, vec![7])]);
        assert_eq!(found(&db, "2,200"), Vec::<(i32, Vec<u32>)>::new());
    }

    #[test]
    fn each_amount_field_travels_with_a_placeholder() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);
        fill(&db, &id, ["3000", "500", "400", "", ""]);

        let value = serde_json::to_value(form_view::payslip_view(&db, &id, DOT).unwrap()).unwrap();

        assert_eq!(
            value["amounts"][3],
            json!({
                "name": "net",
                "label": "Net",
                "hint": "“Netto”",
                "value": "",
                "placeholder": "2,100.00",
                "check": null,
                "checkNote": ""
            })
        );
    }

    fn add_in(db: &Db, dir: &TempDir, year: i32, month: u32, values: [&str; 3]) -> String {
        let id = edit::add(db, dir.path(), year, month, None, NOW).unwrap().1;
        fill(db, &id, [values[0], values[1], values[2], "", ""]);
        id
    }

    fn checks(db: &Db, id: &str) -> Vec<(PayslipAmount, Option<PayslipCheck>, String)> {
        form_view::payslip_view(db, id, DOT)
            .unwrap()
            .amounts
            .into_iter()
            .filter(|a| a.name != PayslipAmount::Payout)
            .map(|a| (a.name, a.check, a.check_note))
            .collect()
    }

    #[test]
    fn social_insurance_that_moves_with_brutto_unchanged_is_marked_odd_with_the_earlier_months() {
        let (dir, db) = open();
        add_in(&db, &dir, 2026, 1, ["3450", "504", "400"]);
        add_in(&db, &dir, 2026, 2, ["3450", "504", "400"]);
        let march = add_in(&db, &dir, 2026, 3, ["3450", "540", "400"]);

        assert_eq!(
            checks(&db, &march),
            [
                (
                    PayslipAmount::Gross,
                    Some(PayslipCheck::Same),
                    "January 3,450.00 · February 3,450.00".to_string()
                ),
                (
                    PayslipAmount::Social,
                    Some(PayslipCheck::Odd),
                    "Brutto unchanged · January 504.00 · February 504.00".to_string()
                ),
                (
                    PayslipAmount::Tax,
                    Some(PayslipCheck::Same),
                    "January 400.00 · February 400.00".to_string()
                ),
                (PayslipAmount::Net, None, String::new()),
            ]
        );
    }

    #[test]
    fn a_typed_net_is_checked_against_the_default_net_of_the_two_months_before() {
        for (net, expected, note) in [
            (
                "2546",
                PayslipCheck::Same,
                "January 2,546.00 · February 2,546.00",
            ),
            (
                "2600",
                PayslipCheck::Up,
                "Brutto unchanged: LSt or an allowance changed? · January 2,546.00 · February 2,546.00",
            ),
            (
                "2500",
                PayslipCheck::Down,
                "Brutto unchanged: LSt or an allowance changed? · January 2,546.00 · February 2,546.00",
            ),
        ] {
            let (dir, db) = open();
            add_in(&db, &dir, 2026, 1, ["3450", "504", "400"]);
            add_in(&db, &dir, 2026, 2, ["3450", "504", "400"]);
            let id = add_in(&db, &dir, 2026, 3, ["3450", "504", "400"]);
            change(&db, &id, amount(PayslipAmount::Net, net));

            assert_eq!(
                checks(&db, &id).pop().unwrap(),
                (PayslipAmount::Net, Some(expected), note.to_string()),
                "{net}"
            );
        }
    }

    #[test]
    fn a_typed_net_moving_against_brutto_is_odd_and_an_empty_net_has_no_mark() {
        let (dir, db) = open();
        add_in(&db, &dir, 2026, 1, ["3450", "504", "400"]);
        add_in(&db, &dir, 2026, 2, ["3450", "504", "400"]);
        let march = add_in(&db, &dir, 2026, 3, ["3600", "504", "400"]);

        assert_eq!(
            checks(&db, &march).pop().unwrap(),
            (PayslipAmount::Net, None, String::new())
        );

        change(&db, &march, amount(PayslipAmount::Net, "2400"));

        assert_eq!(
            checks(&db, &march).pop().unwrap(),
            (
                PayslipAmount::Net,
                Some(PayslipCheck::Odd),
                "Brutto moved the other way · January 2,546.00 · February 2,546.00".to_string()
            )
        );
    }

    #[test]
    fn january_compares_with_the_previous_years_last_two_payslips() {
        let (dir, db) = open();
        add_in(&db, &dir, 2025, 10, ["3450", "540", "400"]);
        add_in(&db, &dir, 2025, 11, ["3450", "504", "400"]);
        add_in(&db, &dir, 2025, 12, ["3450", "504", "400"]);
        let january = add_in(&db, &dir, 2026, 1, ["3450", "540", "450"]);
        add_in(&db, &dir, 2026, 2, ["3450", "540", "450"]);

        let social = checks(&db, &january)
            .into_iter()
            .find(|(name, _, _)| *name == PayslipAmount::Social)
            .unwrap();

        assert_eq!(
            (social.1, social.2.as_str()),
            (Some(PayslipCheck::Up), "November 504.00 · December 504.00")
        );
    }

    #[test]
    fn the_first_payslip_has_no_marks() {
        let (dir, db) = open();
        let first = add_in(&db, &dir, 2026, 1, ["3450", "504", "400"]);

        assert!(
            checks(&db, &first)
                .iter()
                .all(|(_, check, note)| check.is_none() && note.is_empty())
        );
    }

    #[test]
    fn a_payslip_is_only_compared_with_the_ones_before_it_in_time() {
        let (dir, db) = open();
        let march = add_in(&db, &dir, 2026, 3, ["3450", "504", "400"]);
        add_in(&db, &dir, 2026, 4, ["3450", "999", "400"]);
        add_in(&db, &dir, 2027, 1, ["3450", "999", "400"]);

        assert!(
            checks(&db, &march)
                .iter()
                .all(|(_, check, _)| check.is_none())
        );
    }

    #[test]
    fn the_check_travels_in_camel_case() {
        let (dir, db) = open();
        add_in(&db, &dir, 2026, 1, ["3450", "504", "400"]);
        add_in(&db, &dir, 2026, 2, ["3450", "504", "400"]);
        let march = add_in(&db, &dir, 2026, 3, ["3450", "540", "400"]);

        let value =
            serde_json::to_value(form_view::payslip_view(&db, &march, DOT).unwrap()).unwrap();

        assert_eq!(value["amounts"][1]["check"], json!("odd"));
        assert_eq!(
            value["amounts"][1]["checkNote"],
            json!("Brutto unchanged · January 504.00 · February 504.00")
        );
        assert_eq!(value["amounts"][3]["check"], json!(null));
    }

    #[test]
    fn the_form_travels_with_camel_case_field_names_and_amount_names() {
        let (dir, db) = open();
        let id = add(&db, &dir, 7);

        let value = serde_json::to_value(form_view::payslip_view(&db, &id, DOT).unwrap()).unwrap();

        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "amounts",
                "heading",
                "homeOfficeDays",
                "homeOfficeHint",
                "id",
                "month",
                "monthNames",
                "note",
                "open",
                "pdf",
                "title",
                "year"
            ]
        );
        let names: Vec<serde_json::Value> = value["amounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].clone())
            .collect();
        assert_eq!(
            names,
            [
                json!("gross"),
                json!("social"),
                json!("tax"),
                json!("net"),
                json!("payout")
            ]
        );
    }
}

mod annual_payslip {
    use super::*;
    use crate::payslips::{ANNUAL, annual, monthly, period_name};

    const SAME: &str = "The 12 payslips add up to the same";

    /// A payslip of `year`/`month` with Brutto, SV and LSt typed.
    fn typed(db: &Db, dir: &TempDir, year: i32, month: u32, values: [&str; 3]) -> String {
        let id = edit::add(db, dir.path(), year, month, None, NOW).unwrap().1;
        for (name, value) in [
            PayslipAmount::Gross,
            PayslipAmount::Social,
            PayslipAmount::Tax,
        ]
        .into_iter()
        .zip(values)
        {
            change(db, &id, amount(name, value));
        }
        id
    }

    fn twelve_months(db: &Db, dir: &TempDir, year: i32) {
        for month in 1..=12 {
            typed(db, dir, year, month, ["3000", "500", "400"]);
        }
    }

    fn with_days(db: &Db, id: &str, value: &str) {
        change(db, id, days(value));
    }

    fn months_shown(db: &Db, year: i32) -> Vec<u32> {
        view::year_view(db, year, DOT)
            .unwrap()
            .months
            .iter()
            .map(|m| m.month)
            .collect()
    }

    type Total = (String, String, Option<PayslipCheck>, String);

    fn totals(db: &Db, year: i32) -> Vec<Total> {
        view::year_view(db, year, DOT)
            .unwrap()
            .totals
            .into_iter()
            .map(|t| (t.label, t.value, t.check, t.check_note))
            .collect()
    }

    fn total(label: &str, value: &str, check: Option<PayslipCheck>, note: &str) -> Total {
        (label.into(), value.into(), check, note.into())
    }

    mod naming {
        use super::*;

        #[test]
        fn the_annual_payslip_is_month_13_named_in_both_languages_while_months_keep_their_names() {
            assert_eq!(ANNUAL, 13);
            assert_eq!(period_name(13), "Annual payslip (L16)");
            assert_eq!(
                with_lang(Language::De, || period_name(13)),
                "Jahreslohnzettel (L16)"
            );
            for (month, english, german) in [
                (1, "January", "Januar"),
                (7, "July", "Juli"),
                (12, "December", "Dezember"),
            ] {
                assert_eq!(period_name(month), english, "{month}");
                assert_eq!(
                    with_lang(Language::De, || period_name(month)),
                    german,
                    "{month}"
                );
            }
        }

        #[test]
        fn only_a_payslip_of_month_13_is_annual() {
            let (dir, db) = open();
            typed(&db, &dir, 2026, 12, ["1", "1", "1"]);
            typed(&db, &dir, 2026, 13, ["1", "1", "1"]);

            let flags: Vec<(u32, bool)> = db
                .read(|c| payslips(c, 2026))
                .unwrap()
                .iter()
                .map(|p| (p.month, p.is_annual()))
                .collect();

            assert_eq!(flags, [(12, false), (13, true)]);
        }
    }

    mod reading {
        use super::*;

        #[test]
        fn the_annual_payslip_is_found_by_year_and_the_monthly_ones_leave_it_out() {
            let (dir, db) = open();
            typed(&db, &dir, 2026, 3, ["1", "1", "1"]);
            let l16 = typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            typed(&db, &dir, 2025, 5, ["1", "1", "1"]);

            let found = db.read(|c| annual(c, 2026)).unwrap().unwrap();
            let months: Vec<u32> = db
                .read(|c| monthly(c, 2026))
                .unwrap()
                .iter()
                .map(|p| p.month)
                .collect();

            assert_eq!(found.id, l16);
            assert_eq!(months, [3]);
            assert_eq!(db.read(|c| annual(c, 2025)).unwrap(), None);
            assert_eq!(db.read(|c| annual(c, 2024)).unwrap(), None);
        }

        #[test]
        fn the_annual_payslips_days_are_the_years_even_without_any_month() {
            let (dir, db) = open();
            let l16 = typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            with_days(&db, &l16, "25");

            let office = db.read(|c| home_office(c, 2026)).unwrap().unwrap();

            assert_eq!(
                office,
                HomeOffice {
                    days: 25,
                    months: vec![],
                    annual: true
                }
            );
            assert_eq!((office.complete(), office.first_missing()), (true, Some(1)));
        }

        #[test]
        fn the_annual_payslips_days_win_over_the_months_sum_and_leave_month_13_out_of_the_months() {
            let (dir, db) = open();
            let l16 = typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            with_days(&db, &l16, "25");
            let march = typed(&db, &dir, 2026, 3, ["1", "1", "1"]);
            with_days(&db, &march, "8");

            let office = db.read(|c| home_office(c, 2026)).unwrap().unwrap();

            assert_eq!(
                office,
                HomeOffice {
                    days: 25,
                    months: vec![3],
                    annual: true
                }
            );
        }

        #[test]
        fn an_annual_payslip_without_days_does_not_count_and_the_months_answer() {
            let (dir, db) = open();
            typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            let march = typed(&db, &dir, 2026, 3, ["1", "1", "1"]);
            with_days(&db, &march, "8");

            let office = db.read(|c| home_office(c, 2026)).unwrap().unwrap();

            assert_eq!(
                office,
                HomeOffice {
                    days: 8,
                    months: vec![3],
                    annual: false
                }
            );
            assert!(!office.complete());
        }

        #[test]
        fn an_annual_payslip_without_days_and_no_months_with_days_gives_no_home_office() {
            let (dir, db) = open();
            typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            typed(&db, &dir, 2026, 3, ["1", "1", "1"]);

            assert_eq!(db.read(|c| home_office(c, 2026)).unwrap(), None);
        }

        #[test]
        fn the_days_sums_by_month_ignore_the_annual_payslip() {
            let (dir, db) = open();
            let l16 = typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            with_days(&db, &l16, "30");
            let only_annual = db.read(|c| home_office_days(c, 2026)).unwrap();
            let march = typed(&db, &dir, 2026, 3, ["1", "1", "1"]);
            with_days(&db, &march, "8");

            assert_eq!(only_annual, None);
            assert_eq!(
                db.read(|c| home_office_days(c, 2026)).unwrap(),
                Some((3, 8))
            );
            assert_eq!(
                db.read(|c| home_office_days_through(c, 2026, 12)).unwrap(),
                Some(8)
            );
            assert_eq!(
                db.read(|c| home_office_days_through(c, 2026, 13)).unwrap(),
                Some(8)
            );
        }
    }

    mod editing {
        use super::*;

        #[test]
        fn the_annual_payslip_is_added_and_labelled_with_its_name() {
            let (dir, db) = open();

            let (written, id) = edit::add(&db, dir.path(), 2025, 13, None, NOW).unwrap();
            let german = with_lang(Language::De, || {
                edit::add(&db, dir.path(), 2024, 13, None, NOW)
            })
            .unwrap()
            .0;

            assert_eq!(written.label, "Add Payslip Annual payslip (L16) 2025");
            assert_eq!(
                german.label,
                "Lohnzettel Jahreslohnzettel (L16) 2024 hinzufügen"
            );
            assert_eq!(stored(&db, &id).month, 13);
        }

        #[test]
        fn the_annual_payslips_pdf_is_filed_as_the_years_l16() {
            let (dir, db) = open();
            let bytes = b"%PDF demo l16";

            let (_, id) = edit::add(&db, dir.path(), 2025, 13, Some(bytes), NOW).unwrap();

            let row = stored(&db, &id);
            assert_eq!(row.file.as_deref(), Some("docs/2025/payslips/2025-L16.pdf"));
            assert_eq!(row.file_hash, Some(file_hash(bytes)));
            assert_eq!(
                std::fs::read(dir.path().join("docs/2025/payslips/2025-L16.pdf")).unwrap(),
                bytes
            );
        }

        #[test]
        fn a_pdf_attached_to_the_annual_payslip_is_filed_as_the_years_l16() {
            let (dir, db) = open();
            let id = edit::add(&db, dir.path(), 2025, 13, None, NOW).unwrap().1;

            edit::attach(&db, dir.path(), &id, b"%PDF demo l16").unwrap();

            assert_eq!(
                stored(&db, &id).file.as_deref(),
                Some("docs/2025/payslips/2025-L16.pdf")
            );
        }

        #[test]
        fn a_second_annual_payslip_for_the_year_is_refused_in_both_languages() {
            let (dir, db) = open();
            edit::add(&db, dir.path(), 2025, 13, None, NOW).unwrap();

            let english = edit::add(&db, dir.path(), 2025, 13, None, NOW).unwrap_err();
            let german = with_lang(Language::De, || {
                edit::add(&db, dir.path(), 2025, 13, None, NOW)
            })
            .unwrap_err();

            assert!(
                matches!(&english, AppError::InvalidInput(m) if m == "There already is a payslip for Annual payslip (L16) 2025"),
                "{english:?}"
            );
            assert!(
                matches!(&german, AppError::InvalidInput(m) if m == "Für Jahreslohnzettel (L16) 2025 gibt es schon einen Lohnzettel"),
                "{german:?}"
            );
            assert_eq!(months_of(&db, 2025), [13]);
        }

        #[test]
        fn the_annual_payslip_of_another_year_and_a_month_beside_it_are_free() {
            let (dir, db) = open();
            edit::add(&db, dir.path(), 2025, 13, None, NOW).unwrap();

            edit::add(&db, dir.path(), 2024, 13, None, NOW).unwrap();
            edit::add(&db, dir.path(), 2025, 12, None, NOW).unwrap();

            assert_eq!(months_of(&db, 2025), [12, 13]);
            assert_eq!(months_of(&db, 2024), [13]);
        }

        #[test]
        fn a_payslip_moves_to_month_13_and_back_with_labels_naming_both() {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);

            let there = edit::edit(&db, &id, &period(2026, 13)).unwrap().unwrap();
            let moved = stored(&db, &id);
            let back = edit::edit(&db, &id, &period(2026, 12)).unwrap().unwrap();

            assert_eq!(
                there.label,
                "Move Payslip July 2026 to Annual payslip (L16) 2026"
            );
            assert_eq!((moved.year, moved.month), (2026, 13));
            assert_eq!(
                back.label,
                "Move Payslip Annual payslip (L16) 2026 to December 2026"
            );
            assert_eq!(stored(&db, &id).month, 12);
        }

        #[test]
        fn the_annual_payslip_accepts_up_to_366_home_office_days() {
            for (text, expected) in [("201", 201), ("366", 366), ("0", 0)] {
                let (dir, db) = open();
                let id = typed(&db, &dir, 2025, 13, ["1", "1", "1"]);

                with_days(&db, &id, text);

                assert_eq!(stored(&db, &id).home_office_days, Some(expected), "{text}");
            }
        }

        #[test]
        fn the_annual_payslip_refuses_367_days_naming_the_range_in_both_languages() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2025, 13, ["1", "1", "1"]);

            let english = edit::edit(&db, &id, &days("367")).unwrap_err();
            let german =
                with_lang(Language::De, || edit::edit(&db, &id, &days("367"))).unwrap_err();

            assert!(
                matches!(&english, AppError::InvalidField { field, message } if field == "payslip.homeOfficeDays" && message == "A whole number from 0 to 366"),
                "{english:?}"
            );
            assert!(
                matches!(&german, AppError::InvalidField { message, .. } if message == "Eine ganze Zahl von 0 bis 366"),
                "{german:?}"
            );
            assert_eq!(stored(&db, &id).home_office_days, None);
        }

        #[test]
        fn a_month_still_refuses_32_days_and_says_31() {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);

            let err = edit::edit(&db, &id, &days("32")).unwrap_err();

            assert!(
                matches!(&err, AppError::InvalidField { message, .. } if message == "A whole number from 0 to 31"),
                "{err:?}"
            );
        }

        #[test]
        fn an_annual_payslip_with_more_days_than_a_month_cannot_move_to_a_month() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2026, 13, ["1", "1", "1"]);
            with_days(&db, &id, "201");

            let english = edit::edit(&db, &id, &period(2026, 7)).unwrap_err();
            let german =
                with_lang(Language::De, || edit::edit(&db, &id, &period(2026, 7))).unwrap_err();

            assert!(
                matches!(&english, AppError::InvalidInput(m) if m == "Annual payslip (L16) 2026 has more home office days than a month"),
                "{english:?}"
            );
            assert!(
                matches!(&german, AppError::InvalidInput(m) if m == "Jahreslohnzettel (L16) 2026 hat mehr Homeoffice-Tage als ein Monat"),
                "{german:?}"
            );
            assert_eq!(stored(&db, &id).month, 13);
        }

        #[test]
        fn a_payslip_whose_days_fit_a_month_moves_to_and_from_the_annual_payslip() {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);
            with_days(&db, &id, "31");

            change(&db, &id, period(2026, 13));
            assert_eq!(stored(&db, &id).month, 13);
            change(&db, &id, period(2026, 7));

            let row = stored(&db, &id);
            assert_eq!((row.month, row.home_office_days), (7, Some(31)));
        }

        #[test]
        fn a_move_onto_a_taken_annual_payslip_is_refused() {
            let (dir, db) = open();
            let id = add(&db, &dir, 7);
            edit::add(&db, dir.path(), 2026, 13, None, NOW).unwrap();

            let err = edit::edit(&db, &id, &period(2026, 13)).unwrap_err();

            assert!(
                matches!(&err, AppError::InvalidInput(m) if m == "There already is a payslip for Annual payslip (L16) 2026"),
                "{err:?}"
            );
            assert_eq!(stored(&db, &id).month, 7);
        }
    }

    mod year {
        use super::*;

        #[test]
        fn a_past_year_lists_the_annual_payslip_after_december_even_without_one() {
            let (_dir, db) = open();

            let year = view::year_view(&db, 2020, DOT).unwrap();

            assert_eq!(months_shown(&db, 2020), (1..=13).collect::<Vec<u32>>());
            let last = year.months.last().unwrap();
            assert_eq!(
                (
                    last.month,
                    last.name.as_str(),
                    last.id.as_deref(),
                    last.has_pdf
                ),
                (13, "Annual payslip (L16)", None, false)
            );
            let german = with_lang(Language::De, || view::year_view(&db, 2020, DOT)).unwrap();
            assert_eq!(german.months[12].name, "Jahreslohnzettel (L16)");
        }

        #[test]
        fn a_future_year_lists_the_annual_payslip_only_once_it_exists() {
            let (dir, db) = open();
            assert_eq!(months_shown(&db, 2999), (1..=12).collect::<Vec<u32>>());

            let (_, l16) = edit::add(&db, dir.path(), 2999, 13, Some(b"%PDF"), NOW).unwrap();
            change(&db, &l16, amount(PayslipAmount::Gross, "36000"));
            change(&db, &l16, amount(PayslipAmount::Social, "6000"));
            change(&db, &l16, amount(PayslipAmount::Tax, "4800"));

            let year = view::year_view(&db, 2999, DOT).unwrap();

            assert_eq!(months_shown(&db, 2999), (1..=13).collect::<Vec<u32>>());
            let last = year.months.last().unwrap();
            assert_eq!(
                (last.id.as_deref(), last.payout.as_deref(), last.has_pdf),
                (Some(l16.as_str()), None, true)
            );
        }

        #[test]
        fn without_an_annual_payslip_the_totals_are_the_months_sums_and_unchecked() {
            let (dir, db) = open();
            twelve_months(&db, &dir, 2020);

            assert_eq!(
                totals(&db, 2020),
                [
                    total("Gross", "€36,000.00", None, ""),
                    total("Social insurance", "€6,000.00", None, ""),
                    total("Income tax", "€4,800.00", None, ""),
                    total("Net", "€25,200.00", None, ""),
                ]
            );
        }

        #[test]
        fn with_an_annual_payslip_the_totals_are_its_values_marked_same_when_the_months_add_up() {
            let (dir, db) = open();
            twelve_months(&db, &dir, 2020);
            typed(&db, &dir, 2020, 13, ["36000", "6000", "4800"]);

            assert_eq!(
                totals(&db, 2020),
                [
                    total("Gross", "€36,000.00", Some(PayslipCheck::Same), SAME),
                    total(
                        "Social insurance",
                        "€6,000.00",
                        Some(PayslipCheck::Same),
                        SAME
                    ),
                    total("Income tax", "€4,800.00", Some(PayslipCheck::Same), SAME),
                    total("Net", "€25,200.00", None, ""),
                ]
            );
        }

        #[test]
        fn a_total_that_differs_from_the_months_shows_the_annual_value_marked_odd_with_their_sum() {
            let (dir, db) = open();
            twelve_months(&db, &dir, 2020);
            typed(&db, &dir, 2020, 13, ["36500", "6000", "4800"]);

            assert_eq!(
                totals(&db, 2020)[0],
                total(
                    "Gross",
                    "€36,500.00",
                    Some(PayslipCheck::Odd),
                    "The 12 payslips add up to 36,000.00"
                )
            );
        }

        #[test]
        fn before_all_twelve_months_have_the_value_the_annual_totals_carry_no_mark() {
            let (dir, db) = open();
            for month in 1..=3 {
                typed(&db, &dir, 2020, month, ["3000", "500", "400"]);
            }
            typed(&db, &dir, 2020, 13, ["36000", "6000", "4800"]);

            assert_eq!(
                totals(&db, 2020),
                [
                    total("Gross", "€36,000.00", None, ""),
                    total("Social insurance", "€6,000.00", None, ""),
                    total("Income tax", "€4,800.00", None, ""),
                    total("Net", "€25,200.00", None, ""),
                ]
            );
        }

        #[test]
        fn a_total_the_annual_payslip_lacks_is_the_months_sum_beside_its_other_values() {
            let (dir, db) = open();
            twelve_months(&db, &dir, 2020);
            let l16 = edit::add(&db, dir.path(), 2020, 13, None, NOW).unwrap().1;
            change(&db, &l16, amount(PayslipAmount::Gross, "36500"));

            assert_eq!(
                totals(&db, 2020),
                [
                    total(
                        "Gross",
                        "€36,500.00",
                        Some(PayslipCheck::Odd),
                        "The 12 payslips add up to 36,000.00"
                    ),
                    total("Social insurance", "€6,000.00", None, ""),
                    total("Income tax", "€4,800.00", None, ""),
                    total("Net", "€25,200.00", None, ""),
                ]
            );
        }

        #[test]
        fn the_annual_net_total_is_brutto_minus_sv_minus_lst_when_the_l16_has_all_three() {
            let (dir, db) = open();
            twelve_months(&db, &dir, 2020);
            typed(&db, &dir, 2020, 13, ["36500", "6100", "4900"]);

            assert_eq!(totals(&db, 2020)[3], total("Net", "€25,500.00", None, ""));
        }

        #[test]
        fn a_net_stored_on_the_annual_payslip_is_ignored_by_the_net_total() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2020, 7, ["36000", "6000", "4800"]);
            change(&db, &id, amount(PayslipAmount::Net, "20000"));
            change(&db, &id, period(2020, 13));

            assert_eq!(stored(&db, &id).net, Some(2_000_000));
            assert_eq!(totals(&db, 2020)[3], total("Net", "€25,200.00", None, ""));
        }

        #[test]
        fn an_annual_payslip_lacking_brutto_social_or_tax_leaves_the_net_total_to_the_months() {
            for missing in [
                PayslipAmount::Gross,
                PayslipAmount::Social,
                PayslipAmount::Tax,
            ] {
                let (dir, db) = open();
                twelve_months(&db, &dir, 2020);
                let l16 = typed(&db, &dir, 2020, 13, ["36500", "6100", "4900"]);
                change(&db, &l16, amount(missing, ""));

                assert_eq!(
                    totals(&db, 2020)[3],
                    total("Net", "€25,200.00", None, ""),
                    "{missing:?}"
                );
            }
        }

        #[test]
        fn the_annual_payslips_month_row_shows_no_payout_while_a_months_row_does() {
            let (dir, db) = open();
            let june = typed(&db, &dir, 2020, 6, ["3000", "500", "400"]);
            change(&db, &june, amount(PayslipAmount::Payout, "2000"));
            typed(&db, &dir, 2020, 13, ["36000", "6000", "4800"]);

            let year = view::year_view(&db, 2020, DOT).unwrap();
            let listed = view::list(&db, "", DOT).unwrap();

            assert_eq!(year.months[5].payout.as_deref(), Some("€2,000.00"));
            assert_eq!(year.months[12].payout, None);
            assert_eq!(listed[0].months[0].month, 13);
            assert_eq!(listed[0].months[0].payout, None);
            assert_eq!(listed[0].months[7].payout.as_deref(), Some("€2,000.00"));
        }

        #[test]
        fn a_net_and_payout_survive_a_move_to_the_annual_payslip_and_back() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2020, 7, ["3000", "500", "400"]);
            change(&db, &id, amount(PayslipAmount::Net, "2000"));
            change(&db, &id, amount(PayslipAmount::Payout, "1900"));

            change(&db, &id, period(2020, 13));
            change(&db, &id, period(2020, 7));

            let row = stored(&db, &id);
            assert_eq!((row.net, row.payout), (Some(200_000), Some(190_000)));
        }

        #[test]
        fn the_count_adds_l16_without_counting_it_among_the_twelve() {
            let (dir, db) = open();
            for month in 1..=3 {
                typed(&db, &dir, 2999, month, ["1", "1", "1"]);
            }
            let before = view::year_view(&db, 2999, DOT).unwrap().count;
            typed(&db, &dir, 2999, 13, ["1", "1", "1"]);

            let english = view::year_view(&db, 2999, DOT).unwrap().count;
            let german = with_lang(Language::De, || view::year_view(&db, 2999, DOT))
                .unwrap()
                .count;

            assert_eq!(before, "3 of 12 payslips");
            assert_eq!(english, "3 of 12 payslips · L16");
            assert_eq!(german, "3 von 12 Lohnzetteln · L16");
        }

        #[test]
        fn the_home_office_text_names_the_annual_payslip_when_it_has_days() {
            let (dir, db) = open();
            let june = typed(&db, &dir, 2999, 6, ["1", "1", "1"]);
            with_days(&db, &june, "20");
            let before = view::year_view(&db, 2999, DOT).unwrap().home_office_days;
            let l16 = typed(&db, &dir, 2999, 13, ["1", "1", "1"]);
            let without_days = view::year_view(&db, 2999, DOT).unwrap().home_office_days;
            with_days(&db, &l16, "25");

            let english = view::year_view(&db, 2999, DOT).unwrap().home_office_days;
            let german = with_lang(Language::De, || view::year_view(&db, 2999, DOT))
                .unwrap()
                .home_office_days;

            assert_eq!(before.as_deref(), Some("20 days · as of June"));
            assert_eq!(without_days.as_deref(), Some("20 days · as of June"));
            assert_eq!(english.as_deref(), Some("25 days · L16"));
            assert_eq!(german.as_deref(), Some("25 Tage · L16"));
        }

        #[test]
        fn the_annual_days_show_without_any_month_having_days() {
            let (dir, db) = open();
            let l16 = typed(&db, &dir, 2999, 13, ["1", "1", "1"]);
            with_days(&db, &l16, "25");

            let text = view::year_view(&db, 2999, DOT).unwrap().home_office_days;

            assert_eq!(text.as_deref(), Some("25 days · L16"));
        }

        #[test]
        fn the_list_holds_the_annual_payslip_row_even_in_a_future_year() {
            let (dir, db) = open();
            let l16 = typed(&db, &dir, 2999, 13, ["1", "1", "1"]);

            let years = view::list(&db, "", DOT).unwrap();

            assert_eq!(years.len(), 1);
            let months = &years[0].months;
            assert_eq!(months.len(), 1);
            assert_eq!(
                (months[0].month, months[0].id.as_deref()),
                (13, Some(l16.as_str()))
            );
        }

        #[test]
        fn the_search_finds_the_annual_payslip_by_l16_even_when_the_year_has_none() {
            let (dir, db) = open();
            typed(&db, &dir, 2020, 3, ["1", "1", "1"]);
            typed(&db, &dir, 2999, 13, ["1", "1", "1"]);

            let found: Vec<(i32, Vec<u32>)> = view::list(&db, "L16", DOT)
                .unwrap()
                .into_iter()
                .map(|y| (y.year, y.months.iter().map(|m| m.month).collect()))
                .collect();

            assert_eq!(found, [(2999, vec![13]), (2020, vec![13])]);
        }
    }

    mod form {
        use super::*;

        fn hints(form: &form_view::PayslipView) -> Vec<&str> {
            form.amounts.iter().map(|a| a.hint.as_str()).collect()
        }

        #[test]
        fn the_form_is_titled_and_hinted_for_the_l16() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2025, 13, ["36000", "6000", "4800"]);

            let form = form_view::payslip_view(&db, &id, DOT).unwrap();

            assert_eq!(form.title, "Annual payslip (L16) 2025");
            assert_eq!(
                hints(&form),
                [
                    "“Bruttobezüge” (210)",
                    "“Insgesamt einbehaltene SV-Beiträge”",
                    "“Insgesamt einbehaltene Lohnsteuer”",
                ]
            );
            assert_eq!(
                form.home_office_hint,
                "“Telearbeitstage”, the whole year; they answer the tax year's question"
            );
            assert_eq!(form.month_names.len(), 13);
            assert_eq!(form.month_names[12], "Annual payslip (L16)");
        }

        #[test]
        fn the_l16_form_reads_in_german() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2025, 13, ["36000", "6000", "4800"]);

            let form = with_lang(Language::De, || form_view::payslip_view(&db, &id, DOT)).unwrap();

            assert_eq!(form.title, "Jahreslohnzettel (L16) 2025");
            assert_eq!(
                hints(&form),
                [
                    "„Bruttobezüge“ (210)",
                    "„Insgesamt einbehaltene SV-Beiträge“",
                    "„Insgesamt einbehaltene Lohnsteuer“",
                ]
            );
            assert_eq!(
                form.home_office_hint,
                "„Telearbeitstage“, das ganze Jahr; sie beantworten die Frage des Steuerjahres"
            );
            assert_eq!(form.month_names[12], "Jahreslohnzettel (L16)");
        }

        #[test]
        fn the_form_heading_says_this_month_for_a_month_and_this_year_for_the_l16() {
            let (dir, db) = open();
            let march = typed(&db, &dir, 2025, 3, ["3000", "500", "400"]);
            let l16 = typed(&db, &dir, 2025, 13, ["36000", "6000", "4800"]);

            for (id, english, german) in [
                (&march, "This month", "Dieser Monat"),
                (&l16, "This year", "Dieses Jahr"),
            ] {
                let form = form_view::payslip_view(&db, id, DOT).unwrap();
                let form_de =
                    with_lang(Language::De, || form_view::payslip_view(&db, id, DOT)).unwrap();
                assert_eq!(form.heading, english);
                assert_eq!(form_de.heading, german);
            }
        }

        #[test]
        fn a_monthly_form_keeps_its_own_hints_beside_an_annual_payslip() {
            let (dir, db) = open();
            let id = typed(&db, &dir, 2025, 3, ["3000", "500", "400"]);
            typed(&db, &dir, 2025, 13, ["36000", "6000", "4800"]);

            let form = form_view::payslip_view(&db, &id, DOT).unwrap();

            assert_eq!(form.title, "Payslip March 2025");
            assert_eq!(hints(&form)[0], "“Brutto”");
        }

        #[test]
        fn the_l16_form_lists_only_gross_social_and_tax_while_a_monthly_form_lists_all_five() {
            let (dir, db) = open();
            let l16 = typed(&db, &dir, 2025, 13, ["36000", "6000", "4800"]);
            let march = typed(&db, &dir, 2025, 3, ["3000", "500", "400"]);

            let names = |id: &str| -> Vec<PayslipAmount> {
                form_view::payslip_view(&db, id, DOT)
                    .unwrap()
                    .amounts
                    .into_iter()
                    .map(|a| a.name)
                    .collect()
            };

            assert_eq!(
                names(&l16),
                [
                    PayslipAmount::Gross,
                    PayslipAmount::Social,
                    PayslipAmount::Tax
                ]
            );
            assert_eq!(
                names(&march),
                [
                    PayslipAmount::Gross,
                    PayslipAmount::Social,
                    PayslipAmount::Tax,
                    PayslipAmount::Net,
                    PayslipAmount::Payout
                ]
            );
        }

        #[test]
        fn the_l16_form_checks_brutto_social_and_tax_against_the_twelve_months() {
            let (dir, db) = open();
            twelve_months(&db, &dir, 2025);
            let id = typed(&db, &dir, 2025, 13, ["36100", "6000", "4700"]);

            let checks: Vec<(PayslipAmount, Option<PayslipCheck>, String)> =
                form_view::payslip_view(&db, &id, DOT)
                    .unwrap()
                    .amounts
                    .into_iter()
                    .map(|a| (a.name, a.check, a.check_note))
                    .collect();

            assert_eq!(
                checks,
                [
                    (
                        PayslipAmount::Gross,
                        Some(PayslipCheck::Odd),
                        "The 12 payslips add up to 36,000.00".to_string()
                    ),
                    (
                        PayslipAmount::Social,
                        Some(PayslipCheck::Same),
                        SAME.to_string()
                    ),
                    (
                        PayslipAmount::Tax,
                        Some(PayslipCheck::Odd),
                        "The 12 payslips add up to 4,800.00".to_string()
                    ),
                ]
            );
        }

        #[test]
        fn the_l16_form_has_no_marks_until_all_twelve_months_have_the_values() {
            let (dir, db) = open();
            for month in 1..=11 {
                typed(&db, &dir, 2025, month, ["3000", "500", "400"]);
            }
            let id = typed(&db, &dir, 2025, 13, ["36000", "6000", "4800"]);

            let form = form_view::payslip_view(&db, &id, DOT).unwrap();

            assert!(
                form.amounts
                    .iter()
                    .all(|a| a.check.is_none() && a.check_note.is_empty())
            );
        }

        #[test]
        fn january_is_never_compared_with_the_previous_years_annual_payslip() {
            let (dir, db) = open();
            typed(&db, &dir, 2025, 11, ["3450", "504", "400"]);
            typed(&db, &dir, 2025, 12, ["3450", "504", "400"]);
            typed(&db, &dir, 2025, 13, ["41400", "6048", "4800"]);
            let january = typed(&db, &dir, 2026, 1, ["3450", "504", "400"]);

            let checks: Vec<(Option<PayslipCheck>, String)> =
                form_view::payslip_view(&db, &january, DOT)
                    .unwrap()
                    .amounts
                    .into_iter()
                    .take(3)
                    .map(|a| (a.check, a.check_note))
                    .collect();

            assert_eq!(
                checks,
                [
                    (
                        Some(PayslipCheck::Same),
                        "November 3,450.00 · December 3,450.00".to_string()
                    ),
                    (
                        Some(PayslipCheck::Same),
                        "November 504.00 · December 504.00".to_string()
                    ),
                    (
                        Some(PayslipCheck::Same),
                        "November 400.00 · December 400.00".to_string()
                    ),
                ]
            );
        }
    }
}

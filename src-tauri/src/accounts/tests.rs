use super::*;
use crate::test_support::temp_config_dir;

const PRIVATE: &str = "AT241999900000000001";
const HOUSEHOLD: &str = "AT941999900000000002";

fn open() -> (tempfile::TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    (dir, db)
}

fn new_account(name: &str, iban: &str) -> NewAccount {
    NewAccount {
        name: name.into(),
        bank: "Example Sparkasse".into(),
        iban: iban.into(),
        own: true,
        statement_name: None,
        opened_on: None,
        closed_on: None,
    }
}

fn edit_to(name: &str, bank: &str, own: bool) -> AccountEdit {
    AccountEdit {
        name: name.into(),
        bank: bank.into(),
        own,
        statement_name: None,
        opened_on: None,
        closed_on: None,
    }
}

fn with_span(opened: Option<&str>, closed: Option<&str>) -> NewAccount {
    NewAccount {
        opened_on: opened.map(Into::into),
        closed_on: closed.map(Into::into),
        ..new_account("Private", PRIVATE)
    }
}

fn edit_span(opened: Option<&str>, closed: Option<&str>) -> AccountEdit {
    AccountEdit {
        opened_on: opened.map(Into::into),
        closed_on: closed.map(Into::into),
        ..edit_to("Private", "Example Sparkasse", true)
    }
}

fn named(account: &Account, statement_name: Option<&str>) -> AccountEdit {
    AccountEdit {
        statement_name: statement_name.map(Into::into),
        ..edit_to(&account.name, &account.bank, account.own)
    }
}

fn field_error(field: &str, message: &str) -> AppError {
    AppError::InvalidField {
        field: field.into(),
        message: message.into(),
    }
}

#[test]
fn spaces_and_lower_case_are_accepted_in_an_iban() {
    for (input, expected) in [
        (PRIVATE, PRIVATE),
        ("AT24 1999 9000 0000 0001", PRIVATE),
        ("at24 1999 9000 0000 0001", PRIVATE),
        ("  at941999900000000002\n", HOUSEHOLD),
    ] {
        assert_eq!(
            normalize_iban(input),
            Some(expected.to_string()),
            "{input:?}"
        );
    }
}

#[test]
fn an_iban_with_wrong_check_digits_or_a_bad_shape_is_rejected() {
    for input in [
        "AT251999900000000001",
        "AT241999900000000002",
        "",
        "AT24",
        "AT24 1999 9000",
        "1224 1999 9000 0000 0001",
        "ATXX1999900000000001",
        "AT24199990000000000!",
        "AT24199990000000000é",
        "AT2419999000000000011999900000000001999",
    ] {
        assert_eq!(normalize_iban(input), None, "{input:?}");
    }
}

#[test]
fn a_masked_iban_shows_the_country_and_the_last_four_digits() {
    assert_eq!(mask_iban(PRIVATE), "AT•• •••• 0001");
    assert_eq!(mask_iban(HOUSEHOLD), "AT•• •••• 0002");
}

#[test]
fn adding_an_account_trims_it_stores_the_iban_whole_and_lists_it_masked() {
    let (_dir, db) = open();
    let input = NewAccount {
        name: "  Private  ".into(),
        bank: " Example Sparkasse ".into(),
        iban: "at24 1999 9000 0000 0001".into(),
        own: true,
        statement_name: None,
        opened_on: None,
        closed_on: None,
    };

    let (account, written) = add(&db, input, 10).unwrap();

    assert_eq!(
        written,
        Written {
            label: "Add Account Private".into(),
            tables: vec!["accounts".into()]
        }
    );
    let expected = Account {
        id: account.id.clone(),
        name: "Private".into(),
        bank: "Example Sparkasse".into(),
        iban_masked: "AT•• •••• 0001".into(),
        own: true,
        statement_name: None,
        opened_on: None,
        closed_on: None,
    };
    assert_eq!(account, expected);
    assert_eq!(list(&db).unwrap(), vec![expected]);
    let stored = db.read(|c| row(c, &account.id)).unwrap().unwrap();
    assert_eq!(
        stored,
        AccountRow {
            id: account.id,
            name: "Private".into(),
            bank: "Example Sparkasse".into(),
            iban: PRIVATE.into(),
            own: true,
            created_at: 10,
            statement_name: None,
            opened_on: None,
            closed_on: None,
        }
    );
}

#[test]
fn an_account_can_be_marked_as_not_own() {
    let (_dir, db) = open();
    let input = NewAccount {
        own: false,
        ..new_account("Partner", HOUSEHOLD)
    };

    let (account, _) = add(&db, input, 1).unwrap();

    assert!(!account.own);
}

#[test]
fn an_empty_name_is_refused_on_the_name_field() {
    let (_dir, db) = open();
    for name in ["", "   "] {
        let err = add(&db, new_account(name, PRIVATE), 1).unwrap_err();
        assert_eq!(
            err,
            field_error("account.name", "The name can't be empty"),
            "{name:?}"
        );
    }
    assert_eq!(list(&db).unwrap(), vec![]);
}

#[test]
fn an_invalid_iban_is_refused_on_the_iban_field() {
    let (_dir, db) = open();
    let err = add(&db, new_account("Private", "AT251999900000000001"), 1).unwrap_err();
    assert_eq!(err, field_error("account.iban", "This isn't a valid IBAN"));
    assert_eq!(list(&db).unwrap(), vec![]);
}

#[test]
fn an_iban_that_exists_is_refused_however_it_is_written() {
    let (_dir, db) = open();
    add(&db, new_account("Private", PRIVATE), 1).unwrap();

    for iban in [PRIVATE, "at24 1999 9000 0000 0001"] {
        let err = add(&db, new_account("Copy", iban), 2).unwrap_err();
        assert_eq!(
            err,
            field_error("account.iban", "An account with this IBAN exists"),
            "{iban}"
        );
    }
    assert_eq!(list(&db).unwrap().len(), 1);
}

#[test]
fn the_name_is_checked_before_the_iban() {
    let (_dir, db) = open();
    let err = add(&db, new_account("", "nonsense"), 1).unwrap_err();
    assert_eq!(err, field_error("account.name", "The name can't be empty"));
}

#[test]
fn undoing_an_add_removes_the_account() {
    let (_dir, db) = open();
    add(&db, new_account("Private", PRIVATE), 1).unwrap();

    db.undo().unwrap().unwrap();

    assert_eq!(list(&db).unwrap(), vec![]);
}

#[test]
fn accounts_list_in_the_order_they_were_added() {
    let (_dir, db) = open();
    add(&db, new_account("Zebra", PRIVATE), 1).unwrap();
    add(&db, new_account("Alpha", HOUSEHOLD), 2).unwrap();

    let names: Vec<String> = list(&db).unwrap().into_iter().map(|a| a.name).collect();

    assert_eq!(names, vec!["Zebra".to_string(), "Alpha".to_string()]);
}

#[test]
fn editing_changes_name_bank_and_own_but_keeps_the_iban() {
    let (_dir, db) = open();
    let (account, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();

    let written = edit(
        &db,
        &account.id,
        edit_to("  Daily  ", " Example Bank ", false),
    )
    .unwrap();

    assert_eq!(
        written,
        Written {
            label: "Edit Account Daily".into(),
            tables: vec!["accounts".into()]
        }
    );
    assert_eq!(
        list(&db).unwrap(),
        vec![Account {
            id: account.id.clone(),
            name: "Daily".into(),
            bank: "Example Bank".into(),
            iban_masked: "AT•• •••• 0001".into(),
            own: false,
            statement_name: None,
            opened_on: None,
            closed_on: None,
        }]
    );
    let stored = db.read(|c| row(c, &account.id)).unwrap().unwrap();
    assert_eq!(stored.iban, PRIVATE);
    assert_eq!(stored.created_at, 1);
}

#[test]
fn undoing_an_edit_restores_the_account() {
    let (_dir, db) = open();
    let (account, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();
    edit(&db, &account.id, edit_to("Daily", "Other", false)).unwrap();

    db.undo().unwrap().unwrap();

    assert_eq!(list(&db).unwrap(), vec![account]);
}

#[test]
fn editing_an_unknown_account_is_not_found() {
    let (_dir, db) = open();
    let err = edit(&db, "nope", edit_to("Daily", "Bank", true)).unwrap_err();
    assert_eq!(err, AppError::NotFound("No account nope".into()));
}

#[test]
fn editing_to_an_empty_name_is_refused_and_changes_nothing() {
    let (_dir, db) = open();
    let (account, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();

    let err = edit(&db, &account.id, edit_to("  ", "Other", false)).unwrap_err();

    assert_eq!(err, field_error("account.name", "The name can't be empty"));
    assert_eq!(list(&db).unwrap(), vec![account]);
}

#[test]
fn an_account_is_sent_to_the_page_in_camel_case() {
    let account = Account {
        id: "a".into(),
        name: "Private".into(),
        bank: "Example Sparkasse".into(),
        iban_masked: "AT•• •••• 0001".into(),
        own: true,
        statement_name: Some("Alex Beispiel".into()),
        opened_on: Some("2024-03-01".into()),
        closed_on: None,
    };
    assert_eq!(
        serde_json::to_value(&account).unwrap(),
        serde_json::json!({
            "id": "a",
            "name": "Private",
            "bank": "Example Sparkasse",
            "ibanMasked": "AT•• •••• 0001",
            "own": true,
            "statementName": "Alex Beispiel",
            "openedOn": "2024-03-01",
            "closedOn": null
        })
    );
}

#[test]
fn a_statement_name_is_trimmed_and_an_empty_one_is_none_on_add_and_edit() {
    let (_dir, db) = open();
    for (input, expected) in [
        (Some("  Haushalt  "), Some("Haushalt")),
        (Some("   "), None),
        (Some(""), None),
        (None, None),
    ] {
        let (account, _) = add(
            &db,
            NewAccount {
                statement_name: input.map(Into::into),
                ..new_account("Account", PRIVATE)
            },
            1,
        )
        .unwrap();
        assert_eq!(account.statement_name.as_deref(), expected, "add {input:?}");
        assert_eq!(
            list(&db)
                .unwrap()
                .iter()
                .find(|a| a.id == account.id)
                .and_then(|a| a.statement_name.clone())
                .as_deref(),
            expected,
            "listed {input:?}"
        );
        db.undo().unwrap().unwrap();
    }

    let (account, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();
    for (input, expected) in [
        (Some("  Alex Beispiel "), Some("Alex Beispiel")),
        (Some("  "), None),
    ] {
        edit(&db, &account.id, named(&account, input)).unwrap();
        let stored = db.read(|c| row(c, &account.id)).unwrap().unwrap();
        assert_eq!(stored.statement_name.as_deref(), expected, "edit {input:?}");
    }
}

#[test]
fn opening_and_closing_days_are_stored_as_iso_dates_and_listed() {
    let (_dir, db) = open();

    let (account, _) = add(&db, with_span(Some(" 2024-03-01 "), Some("2026-06-30")), 1).unwrap();

    assert_eq!(account.opened_on.as_deref(), Some("2024-03-01"));
    assert_eq!(account.closed_on.as_deref(), Some("2026-06-30"));
    let listed = list(&db).unwrap();
    assert_eq!(listed, vec![account.clone()]);
    let stored = db.read(|c| row(c, &account.id)).unwrap().unwrap();
    assert_eq!(stored.opened_on.as_deref(), Some("2024-03-01"));
    assert_eq!(stored.closed_on.as_deref(), Some("2026-06-30"));
}

#[test]
fn empty_or_blank_opening_and_closing_days_are_none() {
    let (_dir, db) = open();
    for (opened, closed) in [(Some(""), Some("  ")), (None, None), (Some(" "), None)] {
        let (account, _) = add(&db, with_span(opened, closed), 1).unwrap();
        assert_eq!(
            (account.opened_on, account.closed_on),
            (None, None),
            "{opened:?} {closed:?}"
        );
        db.undo().unwrap().unwrap();
    }
}

#[test]
fn a_closing_day_on_the_opening_day_is_accepted() {
    let (_dir, db) = open();

    let (account, _) = add(&db, with_span(Some("2026-05-05"), Some("2026-05-05")), 1).unwrap();

    assert_eq!(account.opened_on, account.closed_on);
}

#[test]
fn a_day_that_is_not_a_date_is_refused_on_its_own_field_on_add_and_edit() {
    let (_dir, db) = open();
    let (existing, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();

    for (opened, closed, field) in [
        (Some("tomorrow"), None, "account.openedOn"),
        (Some("2026-02-30"), None, "account.openedOn"),
        (None, Some("13.11.2026"), "account.closedOn"),
        (Some("2026-01-01"), Some("2026-13-01"), "account.closedOn"),
    ] {
        let on_add = add(
            &db,
            NewAccount {
                iban: HOUSEHOLD.into(),
                ..with_span(opened, closed)
            },
            2,
        )
        .unwrap_err();
        let on_edit = edit(&db, &existing.id, edit_span(opened, closed)).unwrap_err();

        let expected = field_error(field, "This isn't a date");
        assert_eq!(on_add, expected, "add {opened:?} {closed:?}");
        assert_eq!(on_edit, expected, "edit {opened:?} {closed:?}");
    }
    assert_eq!(list(&db).unwrap(), vec![existing]);
}

#[test]
fn an_account_cannot_close_before_it_opened() {
    let (_dir, db) = open();
    let (existing, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();
    let expected = field_error(
        "account.closedOn",
        "The account can't close before it opened",
    );

    let on_add = add(
        &db,
        NewAccount {
            iban: HOUSEHOLD.into(),
            ..with_span(Some("2026-03-01"), Some("2026-02-28"))
        },
        2,
    )
    .unwrap_err();
    let on_edit = edit(
        &db,
        &existing.id,
        edit_span(Some("2026-03-01"), Some("2026-02-28")),
    )
    .unwrap_err();

    assert_eq!(on_add, expected);
    assert_eq!(on_edit, expected);
    assert_eq!(list(&db).unwrap(), vec![existing]);
}

#[test]
fn editing_sets_and_clears_the_opening_and_closing_days() {
    let (_dir, db) = open();
    let (account, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();

    edit(
        &db,
        &account.id,
        edit_span(Some("2025-01-15"), Some(" 2026-09-30")),
    )
    .unwrap();
    let set = db.read(|c| row(c, &account.id)).unwrap().unwrap();
    assert_eq!(
        (set.opened_on.as_deref(), set.closed_on.as_deref()),
        (Some("2025-01-15"), Some("2026-09-30"))
    );

    edit(&db, &account.id, edit_span(Some(""), None)).unwrap();
    let cleared = db.read(|c| row(c, &account.id)).unwrap().unwrap();
    assert_eq!((cleared.opened_on, cleared.closed_on), (None, None));
}

#[test]
fn undoing_an_edit_restores_the_previous_opening_and_closing_days() {
    let (_dir, db) = open();
    let (account, _) = add(&db, with_span(Some("2024-03-01"), None), 1).unwrap();
    edit(
        &db,
        &account.id,
        edit_span(Some("2025-01-01"), Some("2025-12-31")),
    )
    .unwrap();

    db.undo().unwrap().unwrap();

    assert_eq!(list(&db).unwrap(), vec![account]);
}

#[test]
fn editing_only_the_name_of_an_account_writes_only_the_accounts_table() {
    let (_dir, db) = open();
    let (account, _) = add(&db, new_account("Private", PRIVATE), 1).unwrap();

    let written = edit(&db, &account.id, edit_to("Daily", &account.bank, true)).unwrap();

    assert_eq!(written.tables, vec!["accounts".to_string()]);
}

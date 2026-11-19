//! The debug build's made-up data (ADR 0022): seeded on the first launch with an empty data folder, and again
//! after `hamster dev seed --yes`. Each feature adds its seeder to `SEEDERS`; every row goes through
//! `Db::write`, so the demo journal reads like the owner's.

use std::path::Path;

use crate::accounts::{self, AccountRow};
use crate::db::{Change, Db, Op, Source};
use crate::error::AppResult;

mod documents;
mod entries;
mod payslips;
mod statements;
mod subscriptions;

type Seeder = fn() -> AppResult<Option<Op>>;

/// The ops that build the demo data set, in order.
const SEEDERS: &[Seeder] = &[demo_accounts, demo_rules];

/// Made-up accounts at a made-up bank code; the IBANs' check digits are valid.
pub const DEMO_ACCOUNTS: [(&str, &str); 3] = [
    ("Private", "AT241999900000000001"),
    ("Household", "AT941999900000000002"),
    ("Business", "AT671999900000000003"),
];

/// What the other demo statements print for an account, so the transfers between them are recognized.
fn statement_name(account: &str) -> Option<&'static str> {
    match account {
        "Private" => Some("Alex Beispiel"),
        "Household" => Some("HOUSEHOLD"),
        _ => None,
    }
}

fn demo_accounts() -> AppResult<Option<Op>> {
    let demo = DEMO_ACCOUNTS;
    let changes = demo
        .iter()
        .enumerate()
        .map(|(i, (name, iban))| {
            let row = AccountRow {
                id: format!("demo-account-{}", i + 1),
                name: (*name).into(),
                bank: "Example Sparkasse".into(),
                iban: (*iban).into(),
                own: true,
                created_at: i as i64,
                statement_name: statement_name(name).map(Into::into),
                opened_on: None,
                closed_on: None,
            };
            Change::insert(accounts::TABLE, &row)
        })
        .collect::<AppResult<_>>()?;
    Ok(Some(Op::new("Add the demo accounts", changes)))
}

/// The built-in rules and a few of the owner's, so some demo lines arrive decided and some wait for Review.
fn demo_rules() -> AppResult<Option<Op>> {
    use crate::rules::store::{Action, RULES, RuleRow};
    let rule = |n: i64, token: &str, action: Action, item_key: Option<&str>| RuleRow {
        id: format!("demo-rule-{n}"),
        position: n,
        builtin: None,
        contains: serde_json::json!([token]).to_string(),
        amount_cents: None,
        tolerance_cents: 0,
        account_id: None,
        own_counterparty: false,
        action,
        item_key: item_key.map(Into::into),
        subscription_id: None,
        document_id: None,
        created_at: n,
    };
    let mut rows = crate::rules::builtin_rules(0);
    rows.extend([
        rule(1, "NORDWIND", Action::Ignore, None),
        rule(2, "HAUSVERWALTUNG", Action::Ignore, None),
        rule(3, "TANKSTELLE", Action::Ignore, None),
        rule(4, "SEITENWEISE", Action::Anv, Some("literature")),
        rule(5, "SPAR MARKT", Action::Ignore, None),
        rule(6, "STADTWERKE", Action::Ignore, None),
        rule(7, "KUNDE BEISPIEL", Action::Ignore, None),
    ]);
    let changes = rows
        .iter()
        .map(|r| Change::insert(RULES, r))
        .collect::<AppResult<_>>()?;
    Ok(Some(Op::new("Add the demo rules", changes)))
}

/// Seeds the demo data when the database has never been written to; returns how many ops and statements.
pub fn seed_if_empty(db: &Db, config_dir: &Path, today: chrono::NaiveDate) -> AppResult<usize> {
    let written: i64 =
        db.read(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?))?;
    if written > 0 {
        return Ok(0);
    }
    let mut count = 0;
    for seeder in SEEDERS {
        if let Some(op) = seeder()? {
            db.write(op, Source::Seed)?;
            count += 1;
        }
    }
    let now = today
        .and_hms_opt(12, 0, 0)
        .map(|t| t.and_utc().timestamp_millis())
        .unwrap_or_default();
    count += statements::seed(db, config_dir, today)?;
    if crate::taxyears::start_builtin(db, chrono::Datelike::year(&today), now)?.is_some() {
        count += 1;
    }
    // Subscriptions claim their charges before invoices are linked to them, as on a real import.
    count += subscriptions::seed(db, today, now)?;
    count += documents::seed(db, config_dir, today)?;
    count += entries::seed(db, config_dir, chrono::Datelike::year(&today), now)?;
    count += payslips::seed(db, chrono::Datelike::year(&today), now)?;
    Ok(count)
}

/// What `hamster dev seed --yes` removes in the app folder and in every profile: the database, the journal and
/// every stored PDF, so the next launch seeds afresh. Only ever the debug build's own folder.
pub fn reset(config_dir: &Path) -> AppResult<()> {
    reset_folder(config_dir)?;
    let profiles = config_dir.join(crate::profiles::FOLDER);
    if profiles.exists() {
        for entry in std::fs::read_dir(profiles)? {
            let path = entry?.path();
            if path.is_dir() {
                reset_folder(&path)?;
            }
        }
    }
    Ok(())
}

fn reset_folder(dir: &Path) -> AppResult<()> {
    for name in [
        crate::db::FILE_NAME,
        "hamster.sqlite-wal",
        "hamster.sqlite-shm",
        crate::db::journal::FILE_NAME,
    ] {
        let path = dir.join(name);
        if path.exists() {
            std::fs::remove_file(path)?;
        }
    }
    for folder in ["docs", "statements", "snapshots"] {
        let path = dir.join(folder);
        if path.exists() {
            std::fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Change;
    use crate::rules::store::Action;
    use crate::test_support::temp_config_dir;

    fn journal_rows(db: &Db) -> i64 {
        db.read(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?))
            .unwrap()
    }

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 13).unwrap()
    }

    fn statement_numbers(db: &Db, account_id: &str) -> Vec<u32> {
        let mut numbers: Vec<u32> = db
            .read(|c| crate::statements::store::statements_of(c, account_id))
            .unwrap()
            .into_iter()
            .map(|s| s.number)
            .collect();
        numbers.sort_unstable();
        numbers
    }

    /// Kind, item and rule of the decision of every line whose text or detail lines contain `needle`.
    type Outcome = Option<(Action, Option<String>, Option<String>)>;

    fn outcomes_of_lines_containing(db: &Db, needle: &str) -> Vec<Outcome> {
        let decisions = db.read(crate::rules::store::decisions).unwrap();
        let lines: Vec<_> = db
            .read(crate::statements::store::all_transactions)
            .unwrap()
            .into_iter()
            .filter(|l| format!("{} {}", l.text, l.extra).contains(needle))
            .collect();
        assert!(!lines.is_empty(), "no line with {needle}");
        lines
            .iter()
            .map(|l| {
                decisions
                    .get(&l.id)
                    .map(|d| (d.kind, d.item_key.clone(), d.rule_id.clone()))
            })
            .collect()
    }

    fn all_decided_as(db: &Db, needle: &str, kind: Action, item: Option<&str>, rule: &str) {
        let expected = Some((kind, item.map(String::from), Some(rule.to_string())));
        for outcome in outcomes_of_lines_containing(db, needle) {
            assert_eq!(outcome, expected, "{needle}");
        }
    }

    #[test]
    fn seeding_writes_the_accounts_the_rules_each_statement_the_tax_year_each_invoice_the_file_move_and_the_entries()
     {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        assert_eq!(
            seed_if_empty(&db, dir.path(), today()).unwrap(),
            2 + 24 + 1 + 4 + 2 + 1 + 3 + 4 + 1
        );
        let payslips = db.read(|c| crate::payslips::payslips(c, 2026)).unwrap();
        assert_eq!(
            payslips.iter().map(|p| p.month).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            db.read(|c| crate::payslips::home_office_days(c, 2026))
                .unwrap(),
            Some((6, 50))
        );
        let kinds: Vec<_> = crate::year::entries::entries(&db, 2026)
            .unwrap()
            .into_iter()
            .map(|e| e.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                crate::year::entries::EntryKind::Amount,
                crate::year::entries::EntryKind::Trip,
                crate::year::entries::EntryKind::Trip
            ]
        );

        let accounts = accounts::list(&db).unwrap();
        let shown: Vec<(&str, &str, bool)> = accounts
            .iter()
            .map(|a| (a.name.as_str(), a.iban_masked.as_str(), a.own))
            .collect();
        assert_eq!(
            shown,
            vec![
                ("Private", "AT•• •••• 0001", true),
                ("Household", "AT•• •••• 0002", true),
                ("Business", "AT•• •••• 0003", true),
            ]
        );
        assert_eq!(db.undo().unwrap(), None);
    }

    #[test]
    fn the_seed_has_the_built_in_rules_and_seven_demo_rules_in_running_order() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        let ids: Vec<String> = db
            .read(crate::rules::store::rules)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();

        assert_eq!(
            ids,
            [
                "builtin-transfers",
                "builtin-bank-fees",
                "demo-rule-1",
                "demo-rule-2",
                "demo-rule-3",
                "demo-rule-4",
                "demo-rule-5",
                "demo-rule-6",
                "demo-rule-7"
            ]
        );
    }

    #[test]
    fn the_demo_accounts_carry_the_names_other_statements_print_for_them() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        let names: Vec<(String, Option<String>)> = accounts::list(&db)
            .unwrap()
            .into_iter()
            .map(|a| (a.name, a.statement_name))
            .collect();

        assert_eq!(
            names,
            [
                ("Private".to_string(), Some("Alex Beispiel".to_string())),
                ("Household".to_string(), Some("HOUSEHOLD".to_string())),
                ("Business".to_string(), None),
            ]
        );
    }

    #[test]
    fn seeded_lines_arrive_decided_by_the_demo_rules_and_the_rest_wait_for_review() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        all_decided_as(&db, "NORDWIND", Action::Ignore, None, "demo-rule-1");
        all_decided_as(&db, "HAUSVERWALTUNG", Action::Ignore, None, "demo-rule-2");
        all_decided_as(&db, "TANKSTELLE", Action::Ignore, None, "demo-rule-3");
        // The 2026-10-14 line is decided by its linked demo invoice, whose claim beats the rule (ADR 0081).
        let decisions = db.read(crate::rules::store::decisions).unwrap();
        let book_lines: Vec<_> = db
            .read(crate::statements::store::all_transactions)
            .unwrap()
            .into_iter()
            .filter(|l| format!("{} {}", l.text, l.extra).contains("SEITENWEISE"))
            .collect();
        assert!(!book_lines.is_empty());
        for line in book_lines {
            let rule = if line.value_date == "2026-10-14" {
                None
            } else {
                Some("demo-rule-4".to_string())
            };
            let outcome = decisions
                .get(&line.id)
                .map(|d| (d.kind, d.item_key.clone(), d.rule_id.clone()));
            assert_eq!(
                outcome,
                Some((Action::Anv, Some("literature".to_string()), rule)),
                "{}",
                line.value_date
            );
        }
        all_decided_as(&db, "SPAR MARKT", Action::Ignore, None, "demo-rule-5");
        all_decided_as(&db, "STADTWERKE", Action::Ignore, None, "demo-rule-6");
        all_decided_as(&db, "KUNDE BEISPIEL", Action::Ignore, None, "demo-rule-7");
        all_decided_as(
            &db,
            "Kontoführung",
            Action::Ignore,
            None,
            "builtin-bank-fees",
        );
        for needle in ["CAFE", "CLOUDDESK"] {
            for outcome in outcomes_of_lines_containing(&db, needle) {
                assert_eq!(outcome, None, "{needle}");
            }
        }
    }

    #[test]
    fn the_seed_has_four_subscriptions_and_links_the_lines_they_match() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();
        let subscriptions = db.read(crate::subscriptions::store::subscriptions).unwrap();

        let shown: Vec<(&str, Option<&str>, Option<&str>)> = subscriptions
            .iter()
            .map(|s| {
                (
                    s.name.as_str(),
                    s.item_key.as_deref(),
                    s.ended_on.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Household insurance", None, None),
                ("Lumen AI", Some("digital-equipment"), None),
                ("Streamflix", None, None),
                ("Tonfeld Audiobooks", None, Some("2026-06-30")),
            ]
        );
        for (needle, name) in [("STREAMFLIX", "Streamflix"), ("LUMEN AI", "Lumen AI")] {
            let id = subscriptions
                .iter()
                .find(|s| s.name == name)
                .map(|s| s.id.clone());
            for outcome in outcomes_of_lines_containing(&db, needle) {
                assert_eq!(
                    outcome,
                    Some((Action::Subscription, None, id.clone())),
                    "{needle}"
                );
            }
        }
        let linked: std::collections::HashSet<String> = db
            .read(crate::rules::store::decisions)
            .unwrap()
            .into_values()
            .filter_map(|d| d.subscription_id)
            .collect();
        let tonfeld = subscriptions
            .iter()
            .find(|s| s.name == "Tonfeld Audiobooks")
            .unwrap();
        assert!(!linked.contains(&tonfeld.id));
    }

    #[test]
    fn the_household_insurance_lines_are_linked_to_its_subscription_by_the_contract_number() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();
        let id = db
            .read(crate::subscriptions::store::subscriptions)
            .unwrap()
            .into_iter()
            .find(|s| s.name == "Household insurance")
            .map(|s| s.id);

        let outcomes = outcomes_of_lines_containing(&db, "4400-1122");

        assert_eq!(outcomes, vec![Some((Action::Subscription, None, id)); 9]);
    }

    #[test]
    fn seeded_transfers_between_private_and_household_are_decided_by_the_built_in_rule_through_statement_names()
     {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        let to_household = outcomes_of_lines_containing(&db, "HOUSEHOLD");
        let from_private = outcomes_of_lines_containing(&db, "Alex Beispiel");

        let decided = Some((Action::Ignore, None, Some("builtin-transfers".to_string())));
        assert_eq!(to_household, vec![decided.clone(); 11]);
        assert_eq!(from_private, vec![decided; 10]);
    }

    #[test]
    fn every_account_gets_statements_and_household_lacks_february() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        assert_eq!(
            statement_numbers(&db, "demo-account-1"),
            (1..=11).collect::<Vec<u32>>()
        );
        assert_eq!(
            statement_numbers(&db, "demo-account-2"),
            vec![1, 3, 4, 5, 6, 7, 8, 9, 10, 11]
        );
        assert_eq!(statement_numbers(&db, "demo-account-3"), vec![9, 10, 11]);
    }

    #[test]
    fn the_current_months_statement_ends_three_days_before_today() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        let newest = db
            .read(|c| crate::statements::store::statements_of(c, "demo-account-1"))
            .unwrap()
            .remove(0);

        assert_eq!((newest.number, newest.year), (11, 2026));
        assert_eq!(newest.to_date, "2026-11-10");
        assert_eq!(newest.file, "statements/2026/private-011.pdf");
        assert!(dir.path().join(&newest.file).exists());
    }

    #[test]
    fn the_seed_has_four_invoices_filed_by_date_two_linked_one_typed_and_one_undated_in_the_inbox()
    {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();
        let vendors = db.read(crate::documents::store::vendors).unwrap();

        let mut shown: Vec<(String, Option<String>, String, Option<String>)> = db
            .read(crate::documents::store::documents)
            .unwrap()
            .into_iter()
            .map(|d| {
                let vendor = vendors
                    .iter()
                    .find(|v| Some(&v.id) == d.vendor_id.as_ref())
                    .map(|v| v.name.clone())
                    .unwrap_or_default();
                (vendor, d.pay_date, d.file, d.item_key)
            })
            .collect();
        shown.sort();

        assert_eq!(
            shown,
            vec![
                (
                    "Buchhandlung Seitenweise".to_string(),
                    Some("2026-10-14".to_string()),
                    "docs/2026/2026-10-14-buchhandlung-seitenweise.pdf".to_string(),
                    Some("literature".to_string()),
                ),
                (
                    "Ergomoebel Studio".to_string(),
                    Some("2026-08-17".to_string()),
                    "docs/2026/2026-08-17-ergomoebel-studio.pdf".to_string(),
                    Some("work-equipment".to_string()),
                ),
                (
                    "Lumen AI".to_string(),
                    Some("2026-11-10".to_string()),
                    "docs/2026/2026-11-10-lumen-ai.pdf".to_string(),
                    Some("digital-equipment".to_string()),
                ),
                (
                    "Nordbook".to_string(),
                    None,
                    "docs/inbox/nordbook-air-14.pdf".to_string(),
                    None,
                ),
            ]
        );
        for (_, _, file, _) in &shown {
            assert!(dir.path().join(file).exists(), "{file}");
        }
        assert!(
            !dir.path()
                .join("docs/inbox/lumen-invoice-LUM-2026-1110.pdf")
                .exists()
        );
        assert_eq!(db.read(crate::documents::store::links).unwrap().len(), 2);
    }

    #[test]
    fn the_seeded_desk_is_paid_by_a_typed_amount_and_depreciates_over_the_furniture_life() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();
        let desk = db
            .read(crate::documents::store::documents)
            .unwrap()
            .into_iter()
            .find(|d| d.pay_date.as_deref() == Some("2026-08-17"))
            .unwrap();

        let view = crate::documents::view::document(
            &db,
            &desk.id,
            crate::settings::NumberFormat::DotDecimal,
            crate::date::DateOrder::DayFirst,
        )
        .unwrap();

        assert_eq!(desk.paid_cents, Some(148_000));
        assert!(!view.paid_from_lines);
        let depreciation = view.depreciation.unwrap();
        assert_eq!(depreciation.cost, "€1,480.00");
        assert_eq!(depreciation.years, 10);
        assert_eq!(depreciation.slices.len(), 11);
        assert_eq!(depreciation.slices[0].amount, "€74.00");
        assert_eq!(depreciation.slices[0].note.as_deref(), Some("half year"));
    }

    #[test]
    fn the_seed_starts_the_built_in_years_without_writing_a_rules_folder() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();

        let years: Vec<i32> = crate::taxyears::list(&db)
            .unwrap()
            .into_iter()
            .map(|y| y.year)
            .collect();
        let items: Vec<String> = crate::rules::items(&db)
            .unwrap()
            .into_iter()
            .map(|i| i.key)
            .collect();

        assert!(!dir.path().join("rules").exists());
        assert_eq!(years, vec![2026, 2025]);
        assert!(items.contains(&"literature".to_string()));
        assert!(items.contains(&"digital-equipment".to_string()));
    }

    #[test]
    fn seeding_twice_changes_nothing_the_second_time() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        seed_if_empty(&db, dir.path(), today()).unwrap();
        let before = journal_rows(&db);

        assert_eq!(seed_if_empty(&db, dir.path(), today()).unwrap(), 0);
        assert_eq!(journal_rows(&db), before);
        assert_eq!(accounts::list(&db).unwrap().len(), 3);
        assert_eq!(statement_numbers(&db, "demo-account-1").len(), 11);
    }

    #[test]
    fn the_demo_ibans_have_valid_check_digits() {
        let ops = SEEDERS.iter().filter_map(|seeder| seeder().unwrap());
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        for op in ops {
            db.write(op, Source::Seed).unwrap();
        }
        let ibans: Vec<String> = db
            .read(|conn| {
                let mut query = conn.prepare("SELECT iban FROM accounts ORDER BY created_at")?;
                let rows = query.query_map([], |r| r.get(0))?;
                Ok(rows.collect::<Result<_, _>>()?)
            })
            .unwrap();
        for iban in ibans {
            assert_eq!(
                accounts::normalize_iban(&iban),
                Some(iban.clone()),
                "{iban}"
            );
        }
    }

    #[test]
    fn a_database_that_was_written_to_is_not_seeded() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        db.read(|conn| {
            conn.execute_batch("CREATE TABLE things (id TEXT PRIMARY KEY)")?;
            Ok(())
        })
        .unwrap();
        let op = Op::new(
            "Add",
            vec![Change::insert("things", &serde_json::json!({ "id": "a" })).unwrap()],
        );
        db.write(op, Source::Ui).unwrap();
        let before = journal_rows(&db);

        assert_eq!(seed_if_empty(&db, dir.path(), today()).unwrap(), 0);
        assert_eq!(journal_rows(&db), before);
    }

    #[test]
    fn reset_removes_the_data_and_keeps_everything_else() {
        let dir = temp_config_dir();
        let root = dir.path();
        for name in [
            "hamster.sqlite",
            "hamster.sqlite-wal",
            "hamster.sqlite-shm",
            "journal.jsonl",
            "settings.json",
        ] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        for folder in ["docs", "statements", "snapshots", "rules"] {
            std::fs::create_dir_all(root.join(folder).join("2026")).unwrap();
            std::fs::write(root.join(folder).join("2026").join("file.pdf"), "x").unwrap();
        }

        reset(root).unwrap();

        for gone in [
            "hamster.sqlite",
            "hamster.sqlite-wal",
            "hamster.sqlite-shm",
            "journal.jsonl",
            "docs",
            "statements",
            "snapshots",
        ] {
            assert!(!root.join(gone).exists(), "{gone}");
        }
        assert!(root.join("settings.json").exists());
        assert!(root.join("rules").join("2026").join("file.pdf").exists());
    }

    #[test]
    fn reset_clears_the_data_of_every_profile_and_keeps_the_other_files() {
        let dir = temp_config_dir();
        let root = dir.path();
        std::fs::write(root.join("settings.json"), "x").unwrap();
        std::fs::write(root.join("profiles.json"), "x").unwrap();
        let profile_dirs = [
            root.join("profiles").join("a"),
            root.join("profiles").join("b"),
        ];
        for profile in &profile_dirs {
            std::fs::create_dir_all(profile).unwrap();
            for name in ["hamster.sqlite", "journal.jsonl", "settings.json"] {
                std::fs::write(profile.join(name), "x").unwrap();
            }
            for folder in ["docs", "statements", "snapshots"] {
                std::fs::create_dir_all(profile.join(folder)).unwrap();
                std::fs::write(profile.join(folder).join("file.pdf"), "x").unwrap();
            }
        }

        reset(root).unwrap();

        for profile in &profile_dirs {
            for gone in [
                "hamster.sqlite",
                "journal.jsonl",
                "docs",
                "statements",
                "snapshots",
            ] {
                assert!(!profile.join(gone).exists(), "{} {gone}", profile.display());
            }
            assert!(profile.join("settings.json").exists());
        }
        assert!(root.join("settings.json").exists());
        assert!(root.join("profiles.json").exists());
    }

    #[test]
    fn reset_of_an_empty_folder_succeeds() {
        let dir = temp_config_dir();
        reset(dir.path()).unwrap();
    }
}

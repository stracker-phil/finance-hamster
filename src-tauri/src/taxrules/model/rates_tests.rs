use serde_json::json;

use super::rates::{IncomeTax, TaxBracket};
use super::{Cents, Ruleset, SourceRef};
use crate::test_support::rules::{minimal_rules, set};

fn rules_with_tariff(tariff: serde_json::Value) -> serde_json::Value {
    let mut rules = minimal_rules(2026);
    set(&mut rules, "/rates", json!({ "incomeTax": tariff }));
    rules
}

fn ruleset_with_tariff(tariff: serde_json::Value) -> Result<Ruleset, serde_json::Error> {
    serde_json::from_value(rules_with_tariff(tariff))
}

#[test]
fn a_rules_file_without_a_tariff_has_none() {
    let ruleset: Ruleset = serde_json::from_value(minimal_rules(2026)).unwrap();
    assert_eq!(ruleset.rates.income_tax, None);
}

#[test]
fn a_tariff_reads_its_brackets_in_cents_and_is_verified_without_a_source_by_default() {
    let ruleset = ruleset_with_tariff(json!({
        "brackets": [
            { "upTo": 13539.00, "percent": 0 },
            { "upTo": 21992.50, "percent": 20 },
            { "percent": 55 }
        ],
        "verkehrsabsetzbetrag": 496.00
    }))
    .unwrap();

    assert_eq!(
        ruleset.rates.income_tax,
        Some(IncomeTax {
            brackets: vec![
                TaxBracket {
                    up_to: Some(Cents(1_353_900)),
                    percent: 0
                },
                TaxBracket {
                    up_to: Some(Cents(2_199_250)),
                    percent: 20
                },
                TaxBracket {
                    up_to: None,
                    percent: 55
                },
            ],
            verkehrsabsetzbetrag: Cents(49_600),
            verified: true,
            source: None,
        })
    );
}

#[test]
fn a_tariff_reads_its_verified_flag_and_source() {
    let ruleset = ruleset_with_tariff(json!({
        "brackets": [{ "percent": 10 }],
        "verkehrsabsetzbetrag": 0,
        "verified": false,
        "source": { "label": "Demo tariff", "url": "https://example.com/tariff" }
    }))
    .unwrap();

    let tariff = ruleset.rates.income_tax.unwrap();
    assert!(!tariff.verified);
    assert_eq!(
        tariff.source,
        Some(SourceRef {
            label: "Demo tariff".into(),
            url: Some("https://example.com/tariff".into()),
        })
    );
}

#[test]
fn unknown_fields_in_a_tariff_or_a_bracket_are_refused() {
    for (name, tariff) in [
        (
            "tariff",
            json!({ "brackets": [{ "percent": 10 }], "verkehrsabsetzbetrag": 0, "extra": 1 }),
        ),
        (
            "bracket",
            json!({ "brackets": [{ "percent": 10, "rate": 1 }], "verkehrsabsetzbetrag": 0 }),
        ),
    ] {
        assert!(ruleset_with_tariff(tariff).is_err(), "{name}");
    }
}

#[test]
fn a_tariff_needs_its_brackets_and_its_verkehrsabsetzbetrag() {
    for (name, tariff) in [
        ("brackets", json!({ "verkehrsabsetzbetrag": 0 })),
        (
            "verkehrsabsetzbetrag",
            json!({ "brackets": [{ "percent": 10 }] }),
        ),
    ] {
        assert!(ruleset_with_tariff(tariff).is_err(), "{name}");
    }
}

#[test]
fn a_tariff_writes_back_without_its_empty_parts() {
    let rules = rules_with_tariff(json!({
        "brackets": [{ "upTo": 1000.0, "percent": 0 }, { "percent": 20 }],
        "verkehrsabsetzbetrag": 400.0
    }));
    let ruleset: Ruleset = serde_json::from_value(rules).unwrap();

    let written = serde_json::to_value(&ruleset.rates).unwrap();

    assert_eq!(
        written["incomeTax"]["brackets"],
        json!([{ "upTo": 1000.0, "percent": 0 }, { "percent": 20 }])
    );
    let plain: Ruleset = serde_json::from_value(minimal_rules(2026)).unwrap();
    assert_eq!(
        serde_json::to_value(&plain.rates).unwrap(),
        json!({ "kilometergeld": [] })
    );
}

#[test]
fn an_unverified_tariff_counts_with_the_unverified_items_and_rates() {
    for (verified, expected) in [(json!(false), 1), (json!(true), 0)] {
        let ruleset = ruleset_with_tariff(json!({
            "brackets": [{ "percent": 10 }],
            "verkehrsabsetzbetrag": 0,
            "verified": verified.clone()
        }))
        .unwrap();
        assert_eq!(ruleset.unverified_count(), expected, "{verified}");
    }

    let mut rules = rules_with_tariff(json!({
        "brackets": [{ "percent": 10 }],
        "verkehrsabsetzbetrag": 0,
        "verified": false
    }));
    set(&mut rules, "/items/0/verified", json!(false));
    let both: Ruleset = serde_json::from_value(rules).unwrap();
    assert_eq!(both.unverified_count(), 2);
}

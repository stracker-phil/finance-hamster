use super::page::{YearPage, page};
use super::tests::{add_document, add_statement, debit, insert, open_year};
use crate::date::DateOrder;
use crate::db::Db;
use crate::documents::store::{self as documents, LinkRow};
use crate::settings::NumberFormat;
use crate::statements::store::TransactionRow;

fn year_page(db: &Db) -> YearPage {
    page(db, 2026, "", NumberFormat::DotDecimal, DateOrder::DayFirst).unwrap()
}

fn link(db: &Db, document_id: &str, line_id: &str) {
    insert(
        db,
        documents::LINKS,
        &LinkRow {
            id: format!("link-{document_id}-{line_id}"),
            document_id: document_id.into(),
            transaction_id: line_id.into(),
            created_at: 1,
        },
    );
}

/// A finished document on "books" at `share` percent, linked to every line.
fn standing_invoice(share: i64, lines: &[TransactionRow]) -> (tempfile::TempDir, Db) {
    let (dir, db) = open_year();
    add_statement(&db, "statement-1", "account-1", 1, lines);
    add_document(&db, "doc-s", |d| {
        d.item_key = Some("books".into());
        d.pay_date = Some(lines[0].value_date.clone());
        d.work_share = share;
    });
    for line in lines {
        link(&db, "doc-s", &line.id);
    }
    (dir, db)
}

/// Each month as (label, total, [(id, detail, amount)]).
type MonthView<'a> = (&'a str, &'a str, Vec<(&'a str, &'a str, &'a str)>);

fn months(page: &YearPage) -> Vec<MonthView<'_>> {
    page.months
        .iter()
        .map(|m| {
            (
                m.label.as_str(),
                m.total.as_str(),
                m.rows
                    .iter()
                    .map(|r| (r.id.as_str(), r.detail.as_str(), r.amount.as_str()))
                    .collect(),
            )
        })
        .collect()
}

fn category_rows(page: &YearPage) -> Vec<(&str, &str)> {
    page.kennzahlen
        .iter()
        .find(|k| k.kz == "720")
        .expect("Kennzahl 720")
        .rows
        .iter()
        .map(|r| (r.id.as_str(), r.amount.as_str()))
        .collect()
}

#[test]
fn a_standing_invoice_shows_one_row_per_line_in_the_month_of_each_line() {
    let (_dir, db) = standing_invoice(
        100,
        &[
            debit("l-1", "2026-01-05", -1_000, "Hosting"),
            debit("l-2", "2026-02-05", -1_200, "Hosting"),
            debit("l-3", "2026-03-05", -1_500, "Hosting"),
        ],
    );

    let page = year_page(&db);

    assert_eq!(
        months(&page),
        [
            ("January", "€10.00", vec![("doc-s", "5 Jan", "€10.00")]),
            ("February", "€12.00", vec![("doc-s", "5 Feb", "€12.00")]),
            ("March", "€15.00", vec![("doc-s", "5 Mar", "€15.00")]),
        ]
    );
    assert_eq!(page.total, "€37.00");
}

#[test]
fn the_categories_view_shows_a_standing_invoice_once_with_the_sum_of_its_lines() {
    let (_dir, db) = standing_invoice(
        100,
        &[
            debit("l-1", "2026-01-05", -1_000, "Hosting"),
            debit("l-2", "2026-02-05", -1_200, "Hosting"),
            debit("l-3", "2026-03-05", -1_500, "Hosting"),
        ],
    );

    let page = year_page(&db);

    assert_eq!(category_rows(&page), [("doc-s", "€37.00")]);
}

#[test]
fn a_standing_invoice_at_a_work_share_shows_each_lines_share_and_what_was_paid() {
    let (_dir, db) = standing_invoice(
        60,
        &[
            debit("l-1", "2026-01-05", -10_000, "Hosting"),
            debit("l-2", "2026-02-05", -20_000, "Hosting"),
        ],
    );

    let page = year_page(&db);

    assert_eq!(
        months(&page),
        [
            (
                "January",
                "€60.00",
                vec![("doc-s", "5 Jan · €100.00 · 60 % for work", "€60.00")]
            ),
            (
                "February",
                "€120.00",
                vec![("doc-s", "5 Feb · €200.00 · 60 % for work", "€120.00")]
            ),
        ]
    );
    assert_eq!(category_rows(&page), [("doc-s", "€180.00")]);
}

#[test]
fn the_last_line_takes_the_rounding_so_the_months_add_up_to_the_documents_total() {
    let (_dir, db) = standing_invoice(
        50,
        &[
            debit("l-1", "2026-01-05", -3_333, "Hosting"),
            debit("l-2", "2026-02-05", -3_333, "Hosting"),
            debit("l-3", "2026-03-05", -3_333, "Hosting"),
        ],
    );

    let page = year_page(&db);

    let amounts: Vec<&str> = page
        .months
        .iter()
        .flat_map(|m| m.rows.iter().map(|r| r.amount.as_str()))
        .collect();
    assert_eq!(amounts, ["€16.67", "€16.67", "€16.66"]);
    assert_eq!(page.total, "€50.00");
    assert_eq!(category_rows(&page), [("doc-s", "€50.00")]);
}

#[test]
fn two_lines_of_one_document_in_the_same_month_are_two_rows_of_that_month() {
    let (_dir, db) = standing_invoice(
        100,
        &[
            debit("l-1", "2026-04-03", -1_000, "Hosting"),
            debit("l-2", "2026-04-20", -2_500, "Hosting"),
        ],
    );

    let page = year_page(&db);

    assert_eq!(
        months(&page),
        [(
            "April",
            "€35.00",
            vec![("doc-s", "3 Apr", "€10.00"), ("doc-s", "20 Apr", "€25.00")]
        )]
    );
}

#[test]
fn a_document_without_lines_stays_one_row_in_its_payment_month() {
    let (_dir, db) = open_year();
    add_document(&db, "doc-a", |d| {
        d.item_key = Some("books".into());
        d.pay_date = Some("2026-10-14".into());
        d.paid_cents = Some(4_690);
        d.work_share = 60;
    });

    let page = year_page(&db);

    assert_eq!(page.months.len(), 1);
    assert_eq!(page.months[0].label, "October");
    assert_eq!(page.months[0].rows.len(), 1);
    assert_eq!(page.months[0].rows[0].id, "doc-a");
    assert_eq!(page.months[0].rows[0].amount, "€28.14");
}

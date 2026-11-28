//! Drafts without a bank line, which a bank line without an invoice can be given.

use serde::Serialize;
use ts_rs::TS;

use super::store::{self, DocState};
use super::title_of;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::error::AppResult;
use crate::money::{Money, format_money};
use crate::settings::NumberFormat;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct OpenDocument {
    pub id: String,
    pub title: String,
    /// `9 Nov 2026 · €129.00`, `No payment date`.
    pub detail: String,
}

/// The drafts of `year` (by payment date) and the undated ones that pay no bank line yet, newest first.
pub fn for_year(
    db: &Db,
    year: i32,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<OpenDocument>> {
    let vendors = db.read(store::vendors)?;
    let linked: std::collections::HashSet<String> = db
        .read(store::links)?
        .into_iter()
        .map(|l| l.document_id)
        .collect();
    let mut open: Vec<_> = db
        .read(store::documents)?
        .into_iter()
        .filter(|d| d.state == DocState::Draft && !linked.contains(&d.id))
        .filter_map(|d| {
            let day = d.pay_date.as_deref().and_then(date::parse);
            if day.is_some_and(|day| chrono::Datelike::year(&day) != year) {
                return None;
            }
            Some((day, d))
        })
        .collect();
    open.sort_by_key(|a| std::cmp::Reverse(a.0));
    Ok(open
        .into_iter()
        .map(|(day, d)| {
            let when = day.map_or_else(
                || crate::tr!("No payment date", "Kein Zahlungsdatum"),
                |day| date::day_month_year(day, order),
            );
            let amount = d.paid_cents.or(d.invoice_cents).map(|cents| {
                format_money(
                    &Money {
                        cents,
                        currency: d
                            .invoice_currency
                            .clone()
                            .filter(|_| d.paid_cents.is_none())
                            .unwrap_or_else(|| "EUR".into()),
                    },
                    format,
                )
            });
            OpenDocument {
                id: d.id.clone(),
                title: title_of(&d, &vendors),
                detail: amount.map_or(when.clone(), |a| format!("{when} · {a}")),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Change, Op, Source};
    use crate::documents::store::{DocumentRow, LinkRow};
    use crate::i18n::with_lang;
    use crate::settings::Language;
    use crate::statements::file_hash;
    use crate::statements::import_tests::open_with_accounts;
    use crate::statements::store::{self as statements, StatementRow, TransactionRow};
    use serde::Serialize;

    const FORMAT: NumberFormat = NumberFormat::DotDecimal;
    const ORDER: DateOrder = DateOrder::DayFirst;

    fn insert(db: &Db, table: &str, row: &impl Serialize) {
        db.write(
            Op::new("Insert", vec![Change::insert(table, row).unwrap()]),
            Source::Seed,
        )
        .unwrap();
    }

    fn draft(db: &Db, id: &str, patch: impl FnOnce(&mut DocumentRow)) {
        let mut doc = DocumentRow {
            id: id.into(),
            state: DocState::Draft,
            file: format!("docs/inbox/{id}.pdf"),
            original_name: format!("{id}.pdf"),
            file_hash: file_hash(id.as_bytes()),
            vendor_id: None,
            pay_date: None,
            paid_cents: None,
            item_key: None,
            work_share: 100,
            note: String::new(),
            invoice_cents: None,
            invoice_currency: None,
            invoice_number: None,
            invoice_date: None,
            created_at: 1,
            finished_at: None,
            excluded_at: None,
            exclude_reason: None,
            useful_life: None,
        };
        patch(&mut doc);
        insert(db, store::DOCUMENTS, &doc);
    }

    fn dated(day: &str) -> impl FnOnce(&mut DocumentRow) {
        let day = day.to_string();
        move |d| d.pay_date = Some(day)
    }

    fn link_to_a_bank_line(db: &Db, document_id: &str) {
        insert(
            db,
            statements::STATEMENTS,
            &StatementRow {
                id: "statement-1".into(),
                account_id: "account-1".into(),
                number: 11,
                year: 2026,
                from_date: "2026-11-01".into(),
                to_date: "2026-11-28".into(),
                old_balance: 0,
                credits: 0,
                debits: 0,
                new_balance: 0,
                layout: "sparkasse".into(),
                file_hash: "statement-hash".into(),
                file: "statements/2026/private-011.pdf".into(),
                pages: 1,
                imported_at: 1,
            },
        );
        insert(
            db,
            statements::TRANSACTIONS,
            &TransactionRow {
                id: "l-1".into(),
                statement_id: "statement-1".into(),
                account_id: "account-1".into(),
                page: 1,
                row: 1,
                value_date: "2026-11-10".into(),
                cents: -12_900,
                text: "Lastschrift PIXELFORGE".into(),
                extra: "[]".into(),
                counterparty: None,
                counterparty_iban: None,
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
            },
        );
        insert(
            db,
            store::LINKS,
            &LinkRow {
                id: format!("link-{document_id}"),
                document_id: document_id.into(),
                transaction_id: "l-1".into(),
                created_at: 1,
            },
        );
    }

    fn open(db: &Db) -> Vec<OpenDocument> {
        for_year(db, 2026, FORMAT, ORDER).unwrap()
    }

    fn ids(open: &[OpenDocument]) -> Vec<&str> {
        open.iter().map(|d| d.id.as_str()).collect()
    }

    #[test]
    fn a_draft_dated_in_the_year_is_offered() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-a", dated("2026-11-09"));

        assert_eq!(
            open(&db),
            vec![OpenDocument {
                id: "doc-a".into(),
                title: "doc-a".into(),
                detail: "9 Nov 2026".into(),
            }]
        );
    }

    #[test]
    fn a_draft_dated_in_another_year_is_not_offered() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-2025", dated("2025-12-31"));
        draft(&db, "doc-2027", dated("2027-01-01"));
        draft(&db, "doc-2026", dated("2026-06-01"));

        assert_eq!(ids(&open(&db)), vec!["doc-2026"]);
    }

    #[test]
    fn finished_and_excluded_documents_are_not_offered() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-finished", |d| {
            d.state = DocState::Finished;
            d.finished_at = Some(2);
            d.pay_date = Some("2026-11-09".into());
        });
        draft(&db, "doc-excluded", |d| {
            d.state = DocState::Excluded;
            d.excluded_at = Some(2);
            d.pay_date = Some("2026-11-09".into());
        });
        draft(&db, "doc-draft", dated("2026-11-09"));

        assert_eq!(ids(&open(&db)), vec!["doc-draft"]);
    }

    #[test]
    fn a_draft_that_pays_a_bank_line_is_not_offered() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-linked", dated("2026-11-10"));
        draft(&db, "doc-free", dated("2026-11-09"));
        link_to_a_bank_line(&db, "doc-linked");

        assert_eq!(ids(&open(&db)), vec!["doc-free"]);
    }

    #[test]
    fn an_undated_draft_is_offered_last_without_a_payment_date() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-undated", |_| {});
        draft(&db, "doc-old", dated("2026-01-05"));

        assert_eq!(
            open(&db),
            vec![
                OpenDocument {
                    id: "doc-old".into(),
                    title: "doc-old".into(),
                    detail: "5 Jan 2026".into(),
                },
                OpenDocument {
                    id: "doc-undated".into(),
                    title: "doc-undated".into(),
                    detail: "No payment date".into(),
                },
            ]
        );
    }

    #[test]
    fn an_undated_draft_reads_german_in_german() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-undated", |_| {});

        let german = with_lang(Language::De, || open(&db));

        assert_eq!(german[0].detail, "Kein Zahlungsdatum");
    }

    #[test]
    fn the_newest_payment_date_comes_first() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-mar", dated("2026-03-02"));
        draft(&db, "doc-nov", dated("2026-11-20"));
        draft(&db, "doc-jul", dated("2026-07-15"));
        draft(&db, "doc-none", |_| {});

        assert_eq!(
            ids(&open(&db)),
            vec!["doc-nov", "doc-jul", "doc-mar", "doc-none"]
        );
    }

    #[test]
    fn the_detail_shows_the_typed_paid_amount_in_euros() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-a", |d| {
            d.pay_date = Some("2026-11-09".into());
            d.paid_cents = Some(12_900);
            d.invoice_cents = Some(14_000);
            d.invoice_currency = Some("USD".into());
        });

        assert_eq!(open(&db)[0].detail, "9 Nov 2026 · €129.00");
    }

    #[test]
    fn the_detail_shows_the_invoice_amount_in_its_currency_without_a_paid_amount() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-a", |d| {
            d.pay_date = Some("2026-11-09".into());
            d.invoice_cents = Some(12_900);
            d.invoice_currency = Some("USD".into());
        });
        draft(&db, "doc-b", |d| {
            d.pay_date = Some("2026-11-08".into());
            d.invoice_cents = Some(5_000);
        });

        let details: Vec<_> = open(&db).into_iter().map(|d| d.detail).collect();

        assert_eq!(
            details,
            vec!["9 Nov 2026 · USD 129.00", "8 Nov 2026 · €50.00"]
        );
    }

    #[test]
    fn an_undated_draft_with_an_amount_shows_both() {
        let (_dir, db) = open_with_accounts();
        draft(&db, "doc-a", |d| d.paid_cents = Some(990));

        assert_eq!(open(&db)[0].detail, "No payment date · €9.90");
    }

    #[test]
    fn an_open_document_serializes_in_camel_case() {
        let value = serde_json::to_value(OpenDocument {
            id: "doc-a".into(),
            title: "Pixelforge Ltd. invoice".into(),
            detail: "No payment date".into(),
        })
        .unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "id": "doc-a",
                "title": "Pixelforge Ltd. invoice",
                "detail": "No payment date"
            })
        );
    }
}

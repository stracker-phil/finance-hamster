//! The PDFs of one kind in the order the list they were opened from shows them, so a document's page can step
//! through that list. The page fetches it once and keeps it while stepping.

use std::collections::HashSet;

use super::SourceKind;
use crate::date::DateOrder;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::search::Target;
use crate::settings::NumberFormat;
use crate::year::page::{RowKind, YearRow};

/// How the list a PDF was opened from is filtered and ordered.
#[derive(Clone, Copy, Debug)]
pub struct Origin<'a> {
    /// The tax year a document was opened from; None for Dokumente.
    pub year: Option<i32>,
    /// The list's filter text.
    pub query: &'a str,
    /// The tax year page showed its rows by month, not by Kennzahl.
    pub by_month: bool,
}

/// Every PDF of `kind` its list shows, top to bottom. A document opened from a tax year steps through what that
/// year's page shows, carried depreciation slices included.
pub fn sequence(
    db: &Db,
    kind: SourceKind,
    origin: Origin,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<Target>> {
    let query = origin.query;
    Ok(match (kind, origin.year) {
        (SourceKind::Document, Some(year)) => year_documents(db, year, origin, format, order)?
            .into_iter()
            .map(|document_id| Target::Document {
                document_id,
                year: Some(year),
            })
            .collect(),
        (SourceKind::Document, None) => listed_documents(db, None, query, format, order)?
            .into_iter()
            .map(|document_id| Target::Document {
                document_id,
                year: None,
            })
            .collect(),
        (SourceKind::Statement, _) => crate::statements::documents::list(db, query, format, order)?
            .into_iter()
            .flat_map(|a| a.statements)
            .map(|s| Target::Statement { statement_id: s.id })
            .collect(),
        (SourceKind::Payslip, _) => crate::payslips::view::list(db, query, format)?
            .into_iter()
            .flat_map(|y| y.months)
            .filter_map(|m| Some(Target::Payslip { payslip_id: m.id? }))
            .collect(),
        (SourceKind::Other, _) => crate::others::view::list(db, query, order)?
            .into_iter()
            .flat_map(|g| g.documents)
            .map(|o| Target::Other { other_id: o.id })
            .collect(),
        // One per year, shown on its own.
        (SourceKind::YearNotes, _) => Vec::new(),
    })
}

/// The documents list's ids, only the `year` group with one.
fn listed_documents(
    db: &Db,
    year: Option<i32>,
    query: &str,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<String>> {
    Ok(crate::documents::list::documents(db, query, format, order)?
        .into_iter()
        .filter(|g| year.is_none() || g.year == year)
        .flat_map(|g| g.documents)
        .map(|d| d.id)
        .collect())
}

/// The documents the tax year page shows: those needing attention first, then the rows of its Kennzahlen or
/// months. Without the year, the documents list's group for it.
fn year_documents(
    db: &Db,
    year: i32,
    origin: Origin,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<String>> {
    let page = match crate::year::page::page(db, year, origin.query, format, order) {
        Ok(page) => page,
        Err(AppError::NotFound(_)) => {
            return listed_documents(db, Some(year), origin.query, format, order);
        }
        Err(e) => return Err(e),
    };
    let attention = page.attention.into_iter().filter_map(|a| a.document_id);
    let rows: Vec<YearRow> = if origin.by_month {
        page.months.into_iter().flat_map(|m| m.rows).collect()
    } else {
        page.kennzahlen.into_iter().flat_map(|k| k.rows).collect()
    };
    let rows = rows
        .into_iter()
        .filter(|r| r.kind == RowKind::Document)
        .map(|r| r.id);
    let mut seen = HashSet::new();
    Ok(attention
        .chain(rows)
        .filter(|id| seen.insert(id.clone()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Change, Op, Source};
    use crate::documents::add::{self, AddInput};
    use crate::documents::edit::{self, DocumentEdit};
    use crate::payslips::{PAYSLIPS, PayslipRow};
    use crate::test_support::demo::seed_if_empty;
    use crate::test_support::temp_config_dir;
    use tempfile::TempDir;

    const FORMAT: NumberFormat = NumberFormat::DotDecimal;
    const ORDER: DateOrder = DateOrder::DayFirst;

    fn seeded() -> (TempDir, Db) {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();
        seed_if_empty(&db, dir.path(), today).unwrap();
        (dir, db)
    }

    fn add_other(db: &Db, dir: &TempDir, name: &str, now: i64) {
        crate::others::edit::add(db, dir.path(), name, format!("%PDF {name}").as_bytes(), now)
            .unwrap();
    }

    fn add_payslip_without_file(db: &Db, id: &str, year: i32, month: u32) {
        let row = PayslipRow {
            id: id.into(),
            year,
            month,
            file: None,
            file_hash: None,
            gross: Some(345_000),
            social: None,
            tax: None,
            net: None,
            payout: Some(237_460),
            home_office_days: None,
            note: String::new(),
            created_at: 1,
        };
        db.write(
            Op::new(
                "Add a payslip",
                vec![Change::insert(PAYSLIPS, &row).unwrap()],
            ),
            Source::Seed,
        )
        .unwrap();
    }

    /// Adds an invoice for `item`, paid on `pay_date` for `paid` as typed; returns its id.
    fn add_invoice(
        db: &Db,
        dir: &TempDir,
        name: &str,
        item: &str,
        pay_date: &str,
        paid: &str,
    ) -> String {
        let pending = add::prepare(
            db,
            format!("%PDF {name}").into_bytes(),
            format!("{name}.pdf"),
        )
        .unwrap();
        let input = AddInput {
            token: String::new(),
            vendor: name.into(),
            item_key: Some(item.into()),
            line_id: None,
        };
        let (_, id) = add::commit_new(db, dir.path(), pending, &input, 1, Source::Seed).unwrap();
        for change in [
            DocumentEdit::PayDate {
                value: Some(pay_date.into()),
            },
            DocumentEdit::Paid {
                value: Some(paid.into()),
            },
        ] {
            edit::edit(db, &id, &change, 1, Source::Seed).unwrap();
        }
        id
    }

    fn seq(
        db: &Db,
        kind: SourceKind,
        year: Option<i32>,
        query: &str,
        by_month: bool,
    ) -> Vec<Target> {
        sequence(
            db,
            kind,
            Origin {
                year,
                query,
                by_month,
            },
            FORMAT,
            ORDER,
        )
        .unwrap()
    }

    fn document_targets(ids: &[String], year: Option<i32>) -> Vec<Target> {
        ids.iter()
            .map(|id| Target::Document {
                document_id: id.clone(),
                year,
            })
            .collect()
    }

    fn document_ids(targets: &[Target]) -> Vec<String> {
        targets
            .iter()
            .map(|t| match t {
                Target::Document { document_id, .. } => document_id.clone(),
                other => panic!("not a document target: {other:?}"),
            })
            .collect()
    }

    fn year_page(db: &Db, year: i32) -> crate::year::page::YearPage {
        crate::year::page::page(db, year, "", FORMAT, ORDER).unwrap()
    }

    fn attention_ids(page: &crate::year::page::YearPage) -> Vec<String> {
        page.attention
            .iter()
            .filter_map(|a| a.document_id.clone())
            .collect()
    }

    fn document_rows(rows: impl Iterator<Item = YearRow>) -> Vec<String> {
        rows.filter(|r| r.kind == RowKind::Document)
            .map(|r| r.id)
            .collect()
    }

    fn without_repeats(ids: impl Iterator<Item = String>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in ids {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    #[test]
    fn statements_follow_the_statement_list() {
        let (_dir, db) = seeded();
        let expected: Vec<Target> = crate::statements::documents::list(&db, "", FORMAT, ORDER)
            .unwrap()
            .into_iter()
            .flat_map(|a| a.statements)
            .map(|s| Target::Statement { statement_id: s.id })
            .collect();

        assert!(expected.len() > 1);
        assert_eq!(seq(&db, SourceKind::Statement, None, "", false), expected);
    }

    #[test]
    fn a_query_narrows_the_statement_sequence_to_the_matching_statements() {
        let (_dir, db) = seeded();
        let groups = crate::statements::documents::list(&db, "", FORMAT, ORDER).unwrap();
        let all: usize = groups.iter().map(|g| g.statements.len()).sum();
        let query = groups[0].name.clone();
        let expected: Vec<Target> = crate::statements::documents::list(&db, &query, FORMAT, ORDER)
            .unwrap()
            .into_iter()
            .flat_map(|a| a.statements)
            .map(|s| Target::Statement { statement_id: s.id })
            .collect();

        let found = seq(&db, SourceKind::Statement, None, &query, false);

        assert!(!found.is_empty() && found.len() < all);
        assert_eq!(found, expected);
    }

    #[test]
    fn payslips_skip_empty_months_and_carry_their_own_year() {
        let (_dir, db) = seeded();
        add_payslip_without_file(&db, "demo-payslip-2025-12", 2025, 12);
        let expected: Vec<Target> = crate::payslips::view::list(&db, "", FORMAT)
            .unwrap()
            .into_iter()
            .flat_map(|y| y.months)
            .filter_map(|m| Some(Target::Payslip { payslip_id: m.id? }))
            .collect();

        let found = seq(&db, SourceKind::Payslip, None, "", false);

        assert_eq!(found.len(), 7);
        assert_eq!(found, expected);
        assert!(found.contains(&Target::Payslip {
            payslip_id: "demo-payslip-2025-12".into(),
        }));
        assert!(found.contains(&Target::Payslip {
            payslip_id: "demo-payslip-1".into(),
        }));
    }

    #[test]
    fn payslips_step_newest_first_within_a_year_with_the_annual_payslip_first() {
        let (_dir, db) = seeded();
        for (id, month) in [
            ("demo-payslip-2020-03", 3),
            ("demo-payslip-2020-09", 9),
            ("demo-payslip-2020-13", 13),
        ] {
            add_payslip_without_file(&db, id, 2020, month);
        }

        assert_eq!(
            seq(&db, SourceKind::Payslip, None, "2020", false),
            ["13", "09", "03"].map(|month| Target::Payslip {
                payslip_id: format!("demo-payslip-2020-{month}"),
            })
        );
    }

    #[test]
    fn a_query_narrows_the_payslip_sequence_to_the_matching_months() {
        let (_dir, db) = seeded();
        add_payslip_without_file(&db, "demo-payslip-2025-12", 2025, 12);

        assert_eq!(
            seq(&db, SourceKind::Payslip, None, "2025", false),
            [Target::Payslip {
                payslip_id: "demo-payslip-2025-12".into(),
            }]
        );
    }

    #[test]
    fn other_documents_follow_the_other_list_and_a_query_narrows_them() {
        let (dir, db) = seeded();
        for (i, name) in ["Policy.pdf", "Manual.pdf", "Contract.pdf"]
            .into_iter()
            .enumerate()
        {
            add_other(&db, &dir, name, i as i64 + 1);
        }
        let listed = |query: &str| -> Vec<Target> {
            crate::others::view::list(&db, query, ORDER)
                .unwrap()
                .into_iter()
                .flat_map(|g| g.documents)
                .map(|o| Target::Other { other_id: o.id })
                .collect()
        };

        let all = seq(&db, SourceKind::Other, None, "", false);
        let narrowed = seq(&db, SourceKind::Other, None, "manual", false);

        assert_eq!(all.len(), 3);
        assert_eq!(all, listed(""));
        assert_eq!(narrowed.len(), 1);
        assert_eq!(narrowed, listed("manual"));
    }

    #[test]
    fn documents_without_a_year_follow_the_documents_list_including_the_inbox() {
        let (_dir, db) = seeded();
        let groups = crate::documents::list::documents(&db, "", FORMAT, ORDER).unwrap();
        let inbox = groups.iter().find(|g| g.year.is_none()).unwrap();
        let expected: Vec<String> = groups
            .iter()
            .flat_map(|g| g.documents.iter().map(|d| d.id.clone()))
            .collect();

        let found = seq(&db, SourceKind::Document, None, "", false);

        assert_eq!(found, document_targets(&expected, None));
        assert_eq!(found.len(), 4);
        assert!(document_ids(&found).contains(&inbox.documents[0].id));
    }

    #[test]
    fn a_query_narrows_the_documents_sequence() {
        let (_dir, db) = seeded();
        let groups = crate::documents::list::documents(&db, "", FORMAT, ORDER).unwrap();
        let inbox_id = groups.iter().find(|g| g.year.is_none()).unwrap().documents[0]
            .id
            .clone();

        assert_eq!(
            seq(&db, SourceKind::Document, None, "Nordbook", false),
            document_targets(&[inbox_id], None)
        );
        assert_eq!(
            seq(&db, SourceKind::Document, None, "no-such-vendor", false),
            Vec::<Target>::new()
        );
    }

    #[test]
    fn a_tax_year_sequence_starts_with_the_attention_documents_then_the_kennzahl_rows_without_repeats()
     {
        let (_dir, db) = seeded();
        let page = year_page(&db, 2026);
        let attention = attention_ids(&page);
        let rows = document_rows(page.kennzahlen.into_iter().flat_map(|k| k.rows));
        let expected = without_repeats(attention.iter().cloned().chain(rows));

        let found = seq(&db, SourceKind::Document, Some(2026), "", false);

        assert!(!attention.is_empty());
        assert_eq!(found, document_targets(&expected, Some(2026)));
        assert_eq!(document_ids(&found)[..attention.len()], attention[..]);
        assert_eq!(
            without_repeats(document_ids(&found).into_iter()).len(),
            found.len()
        );
    }

    #[test]
    fn by_month_the_tax_year_sequence_follows_the_months_rows_after_the_attention_documents() {
        let (_dir, db) = seeded();
        let page = year_page(&db, 2026);
        let rows = document_rows(page.months.iter().flat_map(|m| m.rows.clone()));
        let expected = without_repeats(attention_ids(&page).into_iter().chain(rows));

        let found = seq(&db, SourceKind::Document, Some(2026), "", true);

        assert_eq!(found, document_targets(&expected, Some(2026)));
    }

    #[test]
    fn a_document_bought_in_an_earlier_year_is_in_the_later_years_sequence_with_that_year() {
        let (dir, db) = seeded();
        let desk = add_invoice(
            &db,
            &dir,
            "Ergo Chairs",
            "work-equipment",
            "2025-06-10",
            "2400,00",
        );
        let page = year_page(&db, 2026);
        let carried = page
            .kennzahlen
            .iter()
            .flat_map(|k| &k.rows)
            .find(|r| r.id == desk)
            .unwrap();

        let found = document_ids(&seq(&db, SourceKind::Document, Some(2026), "", false));

        assert_eq!(carried.carried_from, Some(2025));
        assert_eq!(found.iter().filter(|id| **id == desk).count(), 1);
        assert!(
            seq(&db, SourceKind::Document, Some(2026), "", false)
                .iter()
                .all(|t| matches!(
                    t,
                    Target::Document {
                        year: Some(2026),
                        ..
                    }
                ))
        );
        assert!(
            document_ids(&seq(&db, SourceKind::Document, Some(2025), "", false)).contains(&desk)
        );
    }

    #[test]
    fn a_tax_year_that_does_not_exist_falls_back_to_the_documents_list_group_of_that_year() {
        let (dir, db) = seeded();
        let old = add_invoice(
            &db,
            &dir,
            "Seitenweise Archiv",
            "literature",
            "2024-03-05",
            "12,50",
        );

        assert_eq!(
            seq(&db, SourceKind::Document, Some(2024), "", false),
            document_targets(&[old], Some(2024))
        );
        assert_eq!(
            seq(&db, SourceKind::Document, Some(2031), "", false),
            Vec::<Target>::new()
        );
    }
}

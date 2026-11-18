//! A kept PDF's place among its kind, in the order its tab of Dokumente lists them, so its page can step to the one
//! before or after.

use serde::Serialize;
use ts_rs::TS;

use super::{PdfSource, SourceKind};
use crate::date::DateOrder;
use crate::db::Db;
use crate::error::AppResult;
use crate::search::Target;
use crate::settings::NumberFormat;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Neighbours {
    pub previous: Option<Target>,
    pub next: Option<Target>,
    /// `3 of 12`; empty when the PDF isn't listed.
    pub position: String,
}

/// The neighbours of `source` in its tab's list. A document opened from a tax year (`year`) steps through that
/// year's documents only.
pub fn neighbours(
    db: &Db,
    source: &PdfSource,
    year: Option<i32>,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Neighbours> {
    let listed = listed(db, source.kind, year, format, order)?;
    let Some(at) = listed.iter().position(|t| id_of(t) == source.id) else {
        return Ok(Neighbours {
            previous: None,
            next: None,
            position: String::new(),
        });
    };
    let (n, total) = (at + 1, listed.len());
    Ok(Neighbours {
        previous: at.checked_sub(1).map(|i| listed[i].clone()),
        next: listed.get(at + 1).cloned(),
        position: crate::tr!("{n} of {total}", "{n} von {total}"),
    })
}

fn id_of(target: &Target) -> &str {
    match target {
        Target::Document { document_id, .. } => document_id,
        Target::Statement { statement_id } => statement_id,
        Target::Payslip { payslip_id, .. } => payslip_id,
        Target::Other { other_id } => other_id,
        Target::Documents { .. } | Target::Account { .. } => "",
    }
}

/// Every PDF of `kind` as the list shows it, top to bottom.
fn listed(
    db: &Db,
    kind: SourceKind,
    year: Option<i32>,
    format: NumberFormat,
    order: DateOrder,
) -> AppResult<Vec<Target>> {
    Ok(match kind {
        SourceKind::Document => crate::documents::list::documents(db, "", format, order)?
            .into_iter()
            .filter(|g| year.is_none() || g.year == year)
            .flat_map(|g| g.documents)
            .map(|d| Target::Document {
                document_id: d.id,
                year,
            })
            .collect(),
        SourceKind::Statement => crate::statements::documents::list(db, "", format, order)?
            .into_iter()
            .flat_map(|a| a.statements)
            .map(|s| Target::Statement { statement_id: s.id })
            .collect(),
        SourceKind::Payslip => crate::payslips::view::list(db, "", format)?
            .into_iter()
            .flat_map(|y| {
                let year = y.year;
                y.months.into_iter().filter_map(move |m| {
                    Some(Target::Payslip {
                        payslip_id: m.id?,
                        year,
                    })
                })
            })
            .collect(),
        SourceKind::Other => crate::others::view::list(db, "", order)?
            .into_iter()
            .flat_map(|g| g.documents)
            .map(|o| Target::Other { other_id: o.id })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Change, Op, Source};
    use crate::i18n::with_lang;
    use crate::payslips::{PAYSLIPS, PayslipRow};
    use crate::settings::Language;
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

    fn source(kind: SourceKind, id: &str) -> PdfSource {
        PdfSource {
            kind,
            id: id.into(),
        }
    }

    fn around(db: &Db, kind: SourceKind, id: &str, year: Option<i32>) -> Neighbours {
        neighbours(db, &source(kind, id), year, FORMAT, ORDER).unwrap()
    }

    fn assert_walks_in_order(
        db: &Db,
        kind: SourceKind,
        year: Option<i32>,
        ids: &[String],
        target: impl Fn(&str) -> Target,
    ) {
        assert!(ids.len() > 1);
        let total = ids.len();
        for (i, id) in ids.iter().enumerate() {
            let found = with_lang(Language::En, || around(db, kind, id, year));
            assert_eq!(
                found,
                Neighbours {
                    previous: i.checked_sub(1).map(|p| target(&ids[p])),
                    next: ids.get(i + 1).map(|n| target(n)),
                    position: format!("{} of {total}", i + 1),
                },
                "{kind:?} {id}"
            );
        }
    }

    fn document_ids(db: &Db, year: Option<i32>) -> Vec<String> {
        crate::documents::list::documents(db, "", FORMAT, ORDER)
            .unwrap()
            .into_iter()
            .filter(|g| year.is_none() || g.year == year)
            .flat_map(|g| g.documents)
            .map(|d| d.id)
            .collect()
    }

    #[test]
    fn documents_step_through_every_group_including_the_inbox_when_no_year_is_given() {
        let (_dir, db) = seeded();
        let groups = crate::documents::list::documents(&db, "", FORMAT, ORDER).unwrap();
        let ids = document_ids(&db, None);

        let inbox = groups.iter().find(|g| g.year.is_none()).unwrap();
        assert!(ids.contains(&inbox.documents[0].id));
        assert_eq!(ids.len(), 4);
        assert_walks_in_order(&db, SourceKind::Document, None, &ids, |id| {
            Target::Document {
                document_id: id.into(),
                year: None,
            }
        });
    }

    #[test]
    fn a_document_opened_from_a_tax_year_steps_only_among_that_years_documents_and_keeps_the_year()
    {
        let (_dir, db) = seeded();
        let ids = document_ids(&db, Some(2026));
        let inbox = document_ids(&db, None).len() - ids.len();

        assert_eq!((ids.len(), inbox), (3, 1));
        assert_walks_in_order(&db, SourceKind::Document, Some(2026), &ids, |id| {
            Target::Document {
                document_id: id.into(),
                year: Some(2026),
            }
        });
    }

    #[test]
    fn a_document_outside_the_given_tax_year_has_no_neighbours() {
        let (_dir, db) = seeded();
        let inbox_id = crate::documents::list::documents(&db, "", FORMAT, ORDER)
            .unwrap()
            .into_iter()
            .find(|g| g.year.is_none())
            .unwrap()
            .documents[0]
            .id
            .clone();

        let found = around(&db, SourceKind::Document, &inbox_id, Some(2026));

        assert_eq!(
            found,
            Neighbours {
                previous: None,
                next: None,
                position: String::new()
            }
        );
    }

    #[test]
    fn statements_step_in_the_order_of_the_statement_list() {
        let (_dir, db) = seeded();
        let ids: Vec<String> = crate::statements::documents::list(&db, "", FORMAT, ORDER)
            .unwrap()
            .into_iter()
            .flat_map(|a| a.statements)
            .map(|s| s.id)
            .collect();

        assert_walks_in_order(&db, SourceKind::Statement, None, &ids, |id| {
            Target::Statement {
                statement_id: id.into(),
            }
        });
    }

    #[test]
    fn payslips_step_in_the_order_of_the_list_skip_empty_months_and_carry_their_own_year() {
        let (_dir, db) = seeded();
        let row = PayslipRow {
            id: "demo-payslip-2025-12".into(),
            year: 2025,
            month: 12,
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
        let listed: Vec<(String, i32)> = crate::payslips::view::list(&db, "", FORMAT)
            .unwrap()
            .into_iter()
            .flat_map(|y| {
                let year = y.year;
                y.months
                    .into_iter()
                    .filter_map(move |m| Some((m.id?, year)))
            })
            .collect();
        let ids: Vec<String> = listed.iter().map(|(id, _)| id.clone()).collect();

        assert_eq!(ids.len(), 7);
        assert_walks_in_order(&db, SourceKind::Payslip, None, &ids, |id| {
            let (payslip_id, year) = listed.iter().find(|(l, _)| l == id).unwrap().clone();
            Target::Payslip { payslip_id, year }
        });
        assert!(listed.contains(&("demo-payslip-2025-12".to_string(), 2025)));
        assert!(listed.contains(&("demo-payslip-1".to_string(), 2026)));
    }

    #[test]
    fn other_documents_step_in_the_order_of_the_other_list() {
        let (dir, db) = seeded();
        for (i, name) in ["Policy.pdf", "Manual.pdf", "Contract.pdf"]
            .into_iter()
            .enumerate()
        {
            add_other(&db, &dir, name, i as i64 + 1);
        }
        let ids: Vec<String> = crate::others::view::list(&db, "", ORDER)
            .unwrap()
            .into_iter()
            .flat_map(|g| g.documents)
            .map(|o| o.id)
            .collect();

        assert_eq!(ids.len(), 3);
        assert_walks_in_order(&db, SourceKind::Other, None, &ids, |id| Target::Other {
            other_id: id.into(),
        });
    }

    #[test]
    fn the_position_reads_in_german_when_the_language_is_german() {
        let (_dir, db) = seeded();
        let ids = document_ids(&db, None);

        let found = with_lang(Language::De, || {
            around(&db, SourceKind::Document, &ids[1], None)
        });

        assert_eq!(found.position, "2 von 4");
    }

    #[test]
    fn an_unknown_id_has_no_neighbours_and_an_empty_position() {
        let (_dir, db) = seeded();

        for kind in [
            SourceKind::Document,
            SourceKind::Statement,
            SourceKind::Payslip,
            SourceKind::Other,
        ] {
            assert_eq!(
                around(&db, kind, "no-such-id", None),
                Neighbours {
                    previous: None,
                    next: None,
                    position: String::new()
                },
                "{kind:?}"
            );
        }
    }

    #[test]
    fn the_neighbours_serialize_with_camel_case_names_and_page_tags() {
        let value = serde_json::to_value(Neighbours {
            previous: None,
            next: Some(Target::Payslip {
                payslip_id: "p".into(),
                year: 2026,
            }),
            position: "1 of 2".into(),
        })
        .unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "previous": null,
                "next": { "page": "payslip", "payslipId": "p", "year": 2026 },
                "position": "1 of 2",
            })
        );
    }
}

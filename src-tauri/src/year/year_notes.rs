//! A tax year's notes: free Markdown for what Hamster doesn't keep, such as todos, sources of invoices or
//! expenses outside the Werbungskosten (ADR 0100). Locked with a closed year, whose snapshot keeps them as a PDF.

use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::db::{Change, Db, Op, Source, Written};
use crate::error::AppResult;

const NOTES: &str = "year_notes";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NoteRow {
    pub id: String,
    pub year: i32,
    pub text: String,
    pub updated_at: i64,
}

fn row(db: &Db, year: i32) -> AppResult<Option<NoteRow>> {
    db.read(|conn| {
        Ok(conn
            .query_row(
                &format!("SELECT id, year, text, updated_at FROM {NOTES} WHERE year = ?"),
                [year],
                |r| {
                    Ok(NoteRow {
                        id: r.get(0)?,
                        year: r.get(1)?,
                        text: r.get(2)?,
                        updated_at: r.get(3)?,
                    })
                },
            )
            .optional()?)
    })
}

/// Whether `text` holds no notes, only whitespace.
pub fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// The year's notes; empty when there are none.
pub fn text(db: &Db, year: i32) -> AppResult<String> {
    Ok(row(db, year)?.map(|r| r.text).unwrap_or_default())
}

/// Keeps `text` as the year's notes; blank text removes them. None when nothing changed.
pub fn save(
    db: &Db,
    year: i32,
    text: &str,
    now: i64,
    source: Source,
) -> AppResult<Option<Written>> {
    let before = row(db, year)?;
    let after = NoteRow {
        id: year.to_string(),
        year,
        text: text.to_string(),
        updated_at: now,
    };
    let change = match (&before, is_blank(text)) {
        (Some(old), false) if old.text == text => return Ok(None),
        (None, true) => return Ok(None),
        (Some(old), true) => Change::delete(NOTES, old)?,
        (Some(old), false) => Change::update(NOTES, old, &after)?,
        (None, false) => Change::insert(NOTES, &after)?,
    };
    let label = crate::tr!("Change Notes of {year}", "Notizen zu {year} ändern");
    db.write(Op::new(label, vec![change]), source).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::DateOrder;
    use crate::error::AppError;
    use crate::settings::NumberFormat;
    use crate::year::close;
    use crate::year::tests::open_year;
    use chrono::NaiveDate;

    fn save_ui(db: &Db, year: i32, text: &str, now: i64) -> AppResult<Option<Written>> {
        save(db, year, text, now, Source::Ui)
    }

    fn stored(db: &Db) -> Vec<NoteRow> {
        db.read(|c| {
            let mut query = c.prepare(&format!(
                "SELECT id, year, text, updated_at FROM {NOTES} ORDER BY year"
            ))?;
            let rows = query.query_map([], |r| {
                Ok(NoteRow {
                    id: r.get(0)?,
                    year: r.get(1)?,
                    text: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            })?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap()
    }

    #[test]
    fn a_year_without_notes_has_empty_text() {
        let (_dir, db) = open_year();

        assert_eq!(text(&db, 2026).unwrap(), "");
    }

    #[test]
    fn saving_keeps_the_text_for_its_year_only() {
        let (_dir, db) = open_year();

        let written = save_ui(&db, 2026, "- [ ] Find the phone bill", 10)
            .unwrap()
            .unwrap();

        assert_eq!(written.label, "Change Notes of 2026");
        assert_eq!(text(&db, 2026).unwrap(), "- [ ] Find the phone bill");
        assert_eq!(text(&db, 2025).unwrap(), "");
        assert_eq!(
            stored(&db),
            [NoteRow {
                id: "2026".into(),
                year: 2026,
                text: "- [ ] Find the phone bill".into(),
                updated_at: 10,
            }]
        );
    }

    #[test]
    fn the_label_reads_in_german() {
        let (_dir, db) = open_year();

        let written = crate::i18n::with_lang(crate::settings::Language::De, || {
            save_ui(&db, 2026, "Notiz", 10).unwrap().unwrap()
        });

        assert_eq!(written.label, "Notizen zu 2026 ändern");
    }

    #[test]
    fn saving_other_text_replaces_the_notes_and_the_time() {
        let (_dir, db) = open_year();
        save_ui(&db, 2026, "first", 10).unwrap();

        let written = save_ui(&db, 2026, "second", 20).unwrap();

        assert!(written.is_some());
        assert_eq!(
            stored(&db),
            [NoteRow {
                id: "2026".into(),
                year: 2026,
                text: "second".into(),
                updated_at: 20,
            }]
        );
    }

    #[test]
    fn saving_the_same_text_changes_nothing() {
        let (_dir, db) = open_year();
        save_ui(&db, 2026, "same", 10).unwrap();

        assert!(save_ui(&db, 2026, "same", 20).unwrap().is_none());
        assert_eq!(stored(&db)[0].updated_at, 10);
    }

    #[test]
    fn blank_text_removes_the_notes() {
        for blank in ["", "  \n\t "] {
            let (_dir, db) = open_year();
            save_ui(&db, 2026, "something", 10).unwrap();

            let written = save_ui(&db, 2026, blank, 20).unwrap();

            assert!(written.is_some(), "{blank:?}");
            assert_eq!(text(&db, 2026).unwrap(), "", "{blank:?}");
            assert!(stored(&db).is_empty(), "{blank:?}");
        }
    }

    #[test]
    fn blank_text_without_notes_changes_nothing() {
        let (_dir, db) = open_year();

        assert!(save_ui(&db, 2026, "  ", 10).unwrap().is_none());
        assert!(stored(&db).is_empty());
    }

    #[test]
    fn undoing_a_save_brings_back_the_earlier_text() {
        let (_dir, db) = open_year();
        save_ui(&db, 2026, "first", 10).unwrap();
        save_ui(&db, 2026, "second", 20).unwrap();

        db.undo().unwrap().unwrap();
        assert_eq!(text(&db, 2026).unwrap(), "first");

        db.undo().unwrap().unwrap();
        assert_eq!(text(&db, 2026).unwrap(), "");
    }

    #[test]
    fn undoing_a_removal_brings_the_notes_back() {
        let (_dir, db) = open_year();
        save_ui(&db, 2026, "keep me", 10).unwrap();
        save_ui(&db, 2026, "", 20).unwrap();

        db.undo().unwrap().unwrap();

        assert_eq!(text(&db, 2026).unwrap(), "keep me");
    }

    #[test]
    fn a_closed_year_refuses_changes_to_its_notes_until_reopened() {
        let (dir, db) = open_year();
        save_ui(&db, 2026, "before closing", 10).unwrap();
        close::close(
            &db,
            dir.path(),
            2026,
            NumberFormat::DotDecimal,
            DateOrder::DayFirst,
            NaiveDate::from_ymd_opt(2026, 11, 13).unwrap(),
            500,
            Source::Ui,
        )
        .unwrap();

        for attempt in ["after closing", ""] {
            let err = save_ui(&db, 2026, attempt, 600).unwrap_err();
            assert_eq!(
                err,
                AppError::InvalidInput(
                    "Tax year 2026 is closed; reopen it to change what it counts".into()
                ),
                "{attempt:?}"
            );
        }
        assert_eq!(text(&db, 2026).unwrap(), "before closing");

        close::reopen(&db, 2026, Source::Ui).unwrap();
        save_ui(&db, 2026, "after reopening", 700).unwrap();
        assert_eq!(text(&db, 2026).unwrap(), "after reopening");
    }
}

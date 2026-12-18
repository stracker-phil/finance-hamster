//! What the tax year report says, always in German with FinanzOnline's number format (ADR 0099): every
//! Kennzahl with the value to enter, and the rows behind each one, numbered by the receipt that proves them.

use std::collections::HashMap;

use chrono::NaiveDate;

use super::super::facts::{self, Placed};
use super::super::form::FilingTab;
use super::super::page::{self, RowKind, YearPage};
use super::paid::{self, Paid};
use crate::date::DateOrder;
use crate::db::Db;
use crate::documents::store as documents;
use crate::error::{AppError, AppResult};
use crate::i18n::with_lang;
use crate::money::{format_plain, parse_cents};
use crate::settings::{Language, NumberFormat};
use crate::taxrules::model::Ruleset;
use crate::taxrules::model::items::Counts;
use crate::taxyears::{self, YearState};

const FORMAT: NumberFormat = NumberFormat::CommaDecimal;
const ORDER: DateOrder = DateOrder::DayFirst;

/// Why the report is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Exported(NaiveDate),
    /// The snapshot written while closing the year.
    Closing(NaiveDate),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub year: i32,
    pub ruleset: String,
    pub made: Made,
    pub state: YearState,
    /// The sum to enter, `1.228,40`.
    pub total: String,
    /// Every Kennzahl in FinanzOnline's order, those without an amount too.
    pub kennzahlen: Vec<ReportKennzahl>,
    /// The year's answered questions: label and value with its unit.
    pub answers: Vec<(String, String)>,
    /// What still keeps an open year from being final.
    pub open: Vec<String>,
    pub receipts: Vec<Receipt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReportKennzahl {
    /// The L1 form's tab, `3 · Pendlerpauschale/-euro, Werbungskosten`.
    pub tab: String,
    /// The heading above it within the tab; empty where the tab has none.
    pub group: String,
    pub kz: String,
    pub name: String,
    /// The value to enter, `1.228,40`, `0,00` when nothing counts.
    pub copy: String,
    /// Reported by others: listed for reference, never entered.
    pub reported: bool,
    pub rows: Vec<ReportRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReportRow {
    /// `07.03.2025`, or `ganzjährig` for a slice of an earlier purchase.
    pub date: String,
    pub title: String,
    pub detail: String,
    /// `13,49`.
    pub amount: String,
    pub draft: bool,
    pub proof: Proof,
    /// A document's bank lines in the year, each a row under it.
    pub payments: Vec<ReportPayment>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReportPayment {
    /// `30.03.`: payments are always in the report's year.
    pub date: String,
    /// `Zahlung`, or `Rückzahlung` for money that came back.
    pub label: &'static str,
    /// What left or came back to the account, `120,00`.
    pub amount: String,
}

/// What proves a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The receipt with this number, `B3`.
    Receipt(u32),
    /// Counts only once its PDF is there.
    Missing,
    /// Needs no PDF, such as a trip.
    NotNeeded,
}

/// A PDF behind one or more rows, numbered in the order the rows list them.
#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub number: u32,
    pub kz: String,
    /// The first row it proves, as the table names it.
    pub title: String,
    pub source: ReceiptSource,
    /// The document's note, printed under its rows and on its first page.
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiptSource {
    Document(String),
    /// An amount's evidence PDF, relative to the data folder.
    Evidence(String),
}

pub fn build(db: &Db, year: i32, made: Made) -> AppResult<Report> {
    with_lang(Language::De, || build_german(db, year, made))
}

fn build_german(db: &Db, year: i32, made: Made) -> AppResult<Report> {
    let page = page::page(db, year, "", FORMAT, ORDER)?;
    let row = db.read(|c| taxyears::row(c, year))?.ok_or_else(|| {
        AppError::NotFound(crate::tr!("No tax year {year}", "Kein Steuerjahr {year}"))
    })?;
    let ruleset: Ruleset = serde_json::from_str(&row.rules)?;
    let gathered = facts::gather(db, year, &ruleset, FORMAT, ORDER)?;
    let placed = gathered.placed;
    let paid = paid::of(db, &gathered.payments)?;
    let evidence = evidence_of(db, year)?;
    let mut receipts: Vec<Receipt> = Vec::new();
    let mut kennzahlen = Vec::new();
    let filed = page.filing.iter().flat_map(|tab| {
        tab.groups.iter().flat_map(move |group| {
            group
                .keys
                .iter()
                .map(move |key| (tab_label(tab), &group.title, key))
        })
    });
    for (tab, group, key) in filed {
        let Some(view) = page.kennzahlen.iter().find(|k| &k.key == key) else {
            continue;
        };
        let mut own: Vec<&Placed> = placed.iter().filter(|p| &p.item == key).collect();
        // Whole-year rows first, then by date, oldest first.
        own.sort_by(|a, b| listed_on(a, &paid).cmp(&listed_on(b, &paid)));
        let rows = own
            .into_iter()
            .map(|p| report_row(p, &view.kz, &evidence, &paid, &mut receipts))
            .collect();
        kennzahlen.push(ReportKennzahl {
            tab,
            group: group.clone(),
            kz: view.kz.clone(),
            name: view.name.clone(),
            copy: parse_cents(&view.copy).map_or_else(|| view.copy.clone(), grouped),
            reported: view.reported,
            rows,
        });
    }
    with_notes(db, &mut receipts)?;
    let total: i64 = placed
        .iter()
        .filter(|p| ruleset.counts_of(&p.item) != Counts::TaxCredit)
        .map(|p| p.cents)
        .sum();
    Ok(Report {
        year,
        ruleset: page.ruleset.clone(),
        made,
        state: page.state,
        total: grouped(total),
        answers: answers(&page),
        open: if matches!(made, Made::Closing(_)) {
            Vec::new()
        } else {
            open_points(&page)
        },
        kennzahlen,
        receipts,
    })
}

/// `3 · Pendlerpauschale/-euro, Werbungskosten`, the step left out for a tab the form doesn't have.
fn tab_label(tab: &FilingTab) -> String {
    match tab.step {
        Some(step) => format!("{step} · {}", tab.title),
        None => tab.title.clone(),
    }
}

/// `1.228,40`: grouped thousands, a decimal comma and no currency.
pub(super) fn grouped(cents: i64) -> String {
    format_plain(cents, FORMAT)
}

/// The evidence PDF of each amount that has one.
fn evidence_of(db: &Db, year: i32) -> AppResult<Vec<(String, String)>> {
    Ok(super::super::entries::entries(db, year)?
        .into_iter()
        .filter_map(|e| e.evidence.map(|file| (e.id, file)))
        .collect())
}

fn report_row(
    p: &Placed,
    kz: &str,
    evidence: &[(String, String)],
    paid_by_id: &HashMap<String, Paid>,
    receipts: &mut Vec<Receipt>,
) -> ReportRow {
    let row = &p.row;
    let paid = paid_by_id.get(&row.id);
    let source = match row.kind {
        RowKind::Document => Some(ReceiptSource::Document(row.id.clone())),
        RowKind::Amount | RowKind::Trip => evidence
            .iter()
            .find(|(id, _)| id == &row.id)
            .map(|(_, file)| ReceiptSource::Evidence(file.clone())),
        RowKind::Line => None,
    };
    let title = euro_after(&row.title);
    let proof = match source {
        Some(source) => Proof::Receipt(number_of(source, kz, &title, receipts)),
        None if row.attach => Proof::Missing,
        None => Proof::NotNeeded,
    };
    let date = listed_on(p, paid_by_id).and_then(crate::date::parse);
    ReportRow {
        date: date.map_or_else(
            || "ganzjährig".to_string(),
            |d| d.format("%d.%m.%Y").to_string(),
        ),
        title,
        detail: paid.map_or_else(
            || euro_after(&without_day(&row.detail, p.date.as_deref())),
            |paid| paid.detail.clone(),
        ),
        amount: grouped(p.cents),
        draft: row.draft,
        proof,
        payments: paid.map_or_else(Vec::new, |paid| paid.payments.clone()),
    }
}

/// A document paid through bank lines under its own date, everything else under the day it was placed on.
fn listed_on<'a>(p: &'a Placed, paid: &'a HashMap<String, Paid>) -> Option<&'a str> {
    paid.get(&p.row.id)
        .and_then(|paid| paid.date.as_deref())
        .or(p.date.as_deref())
}

fn with_notes(db: &Db, receipts: &mut [Receipt]) -> AppResult<()> {
    for receipt in receipts {
        if let ReceiptSource::Document(id) = &receipt.source {
            receipt.note = db
                .read(|c| documents::document_by_id(c, id))?
                .map(|d| d.note)
                .filter(|note| !note.is_empty());
        }
    }
    Ok(())
}

/// The receipt's number; a PDF behind several rows keeps the number it got first.
fn number_of(source: ReceiptSource, kz: &str, title: &str, receipts: &mut Vec<Receipt>) -> u32 {
    if let Some(known) = receipts.iter().find(|r| r.source == source) {
        return known.number;
    }
    let number = receipts.len() as u32 + 1;
    receipts.push(Receipt {
        number,
        kz: kz.to_string(),
        title: title.to_string(),
        source,
        note: None,
    });
    number
}

/// The detail without the day it starts with, which the date column already shows.
fn without_day(detail: &str, date: Option<&str>) -> String {
    let day = date.map(|d| facts::day_text(d, ORDER)).unwrap_or_default();
    match detail.strip_prefix(day.as_str()) {
        Some(rest) if !day.is_empty() => rest.trim_start_matches(" · ").to_string(),
        _ => detail.to_string(),
    }
}

/// Amounts the German way, `€1.480,00` as `1.480,00 EUR`: the PDF fonts draw "€" wider than it is, so it runs
/// into the text after it.
fn euro_after(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '€' {
            out.push(c);
            continue;
        }
        let mut number = String::new();
        while let Some(&d) = chars.peek() {
            if !(d.is_ascii_digit() || d == '.' || d == ',') {
                break;
            }
            number.push(d);
            chars.next();
        }
        // A sentence's own full stop or comma after the amount stays outside it.
        let tail = number.trim_end_matches(['.', ',']).len();
        let after = number.split_off(tail);
        if number.is_empty() {
            out.push_str("EUR");
        } else {
            out.push_str(&format!("{number} EUR"));
        }
        out.push_str(&after);
    }
    out
}

fn answers(page: &YearPage) -> Vec<(String, String)> {
    page.questions
        .iter()
        .filter(|q| q.answered)
        .map(|q| {
            let value = match &q.unit {
                Some(unit) => format!("{} {unit}", q.value),
                None => q.value.clone(),
            };
            (q.label.clone(), value)
        })
        .collect()
}

fn open_points(page: &YearPage) -> Vec<String> {
    if page.state == YearState::Closed {
        return Vec::new();
    }
    let mut open: Vec<String> = page
        .attention
        .iter()
        .map(|a| euro_after(&format!("{}: {}", a.title, a.detail)))
        .collect();
    open.extend(
        page.questions
            .iter()
            .filter(|q| !q.answered)
            .map(|q| format!("{}: unbeantwortet", q.label)),
    );
    open
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::*;
    use crate::db::Source;
    use crate::year::entries::{self, NewEntry};
    use crate::year::tests::{
        add_document, add_lines, commuting_rules, debit, link, open_year, open_year_with, rules,
        ruleset,
    };

    const QUESTION_HOME_DAYS: &str = "Telearbeitstage (Homeoffice days): unbeantwortet";
    const QUESTION_PAUSCHALE: &str = "Telearbeitspauschale (from the employer): unbeantwortet";

    fn exported() -> Made {
        Made::Exported(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap())
    }

    fn closing() -> Made {
        Made::Closing(NaiveDate::from_ymd_opt(2026, 11, 13).unwrap())
    }

    fn rich_rules() -> Value {
        let mut rules = rules();
        rules["items"].as_array_mut().unwrap().push(json!({
            "key": "fees", "kz": "727", "name": "Fees", "section": "main", "kind": "amount"
        }));
        rules["items"][3]["vehicle"] = json!("car");
        rules["rates"] = json!({ "kilometergeld": [
            { "vehicle": "car", "perKm": 0.6, "from": "2026-01-01", "to": "2026-12-31" }
        ]});
        rules
    }

    fn finished(db: &Db, id: &str, item: &str, date: &str, cents: i64, share: i64) {
        add_document(db, id, |d| {
            d.item_key = Some(item.into());
            d.pay_date = Some(date.into());
            d.paid_cents = Some(cents);
            d.work_share = share;
        });
    }

    fn two_documents_year() -> (TempDir, Db) {
        let (dir, db) = open_year();
        finished(&db, "doc-a", "books", "2026-10-14", 4_690, 100);
        finished(&db, "doc-b", "phone", "2026-11-02", 12_000, 60);
        (dir, db)
    }

    fn add_entry(db: &Db, dir: &std::path::Path, entry: NewEntry) {
        let ruleset = serde_json::from_value(rich_rules()).unwrap();
        entries::add(db, dir, &ruleset, 2026, &entry, 1, Source::Ui).unwrap();
    }

    /// Books paid twice (added newest first), a phone, a tips amount with evidence, a trip and a fees amount
    /// that still lacks its evidence.
    fn rich_year() -> (TempDir, Db) {
        let (dir, db) = open_year_with(&rich_rules());
        finished(&db, "doc-a", "books", "2026-10-14", 4_690, 100);
        finished(&db, "doc-c", "books", "2026-02-05", 2_000, 100);
        finished(&db, "doc-b", "phone", "2026-03-02", 12_000, 60);
        let receipt = dir.path().join("receipt.pdf");
        std::fs::write(&receipt, b"evidence").unwrap();
        add_entry(
            &db,
            dir.path(),
            NewEntry::Amount {
                item_key: "tips".into(),
                date: "2026-04-01".into(),
                amount: "35".into(),
                text: "Print shop".into(),
                evidence: Some(receipt.to_string_lossy().into_owned()),
            },
        );
        add_entry(
            &db,
            dir.path(),
            NewEntry::Trip {
                item_key: "parking".into(),
                date: "2026-08-10".into(),
                km: "10".into(),
                text: "Client visit".into(),
            },
        );
        add_entry(
            &db,
            dir.path(),
            NewEntry::Amount {
                item_key: "fees".into(),
                date: "2026-05-06".into(),
                amount: "80".into(),
                text: "Exam fee".into(),
                evidence: None,
            },
        );
        (dir, db)
    }

    fn kz<'a>(report: &'a Report, number: &str) -> &'a ReportKennzahl {
        report
            .kennzahlen
            .iter()
            .find(|k| k.kz == number)
            .unwrap_or_else(|| panic!("no Kennzahl {number}"))
    }

    fn proofs(report: &Report, number: &str) -> Vec<Proof> {
        kz(report, number).rows.iter().map(|r| r.proof).collect()
    }

    #[test]
    fn every_entered_kennzahl_is_listed_in_filing_order_and_those_without_rows_are_left_out() {
        let (_dir, db) = two_documents_year();

        let report = build(&db, 2026, exported()).unwrap();

        let entered: Vec<(&str, &str)> = report
            .kennzahlen
            .iter()
            .filter(|k| !k.reported)
            .map(|k| (k.kz.as_str(), k.copy.as_str()))
            .collect();
        assert_eq!(entered, [("720", "46,90"), ("721", "72,00")]);
    }

    #[test]
    fn the_cover_lists_no_kennzahl_with_a_zero_copy_value() {
        let (_dir, db) = two_documents_year();
        add_document(&db, "doc-d", |d| {
            d.state = crate::documents::store::DocState::Draft;
            d.item_key = Some("parking".into());
            d.pay_date = Some("2026-03-03".into());
        });

        let report = build(&db, 2026, exported()).unwrap();

        let copies: Vec<(&str, &str)> = report
            .kennzahlen
            .iter()
            .map(|k| (k.kz.as_str(), k.copy.as_str()))
            .collect();
        assert_eq!(copies, [("720", "46,90"), ("721", "72,00")]);
    }

    #[test]
    fn a_year_without_entries_lists_no_kennzahl_in_the_report() {
        let (_dir, db) = open_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert!(report.kennzahlen.is_empty());
    }

    #[test]
    fn the_total_is_the_sum_of_the_rows_in_the_german_number_format() {
        let (_dir, db) = two_documents_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(report.total, "118,90");
        let rows: Vec<&str> = report
            .kennzahlen
            .iter()
            .flat_map(|k| k.rows.iter().map(|r| r.amount.as_str()))
            .collect();
        assert_eq!(rows, ["46,90", "72,00"]);
    }

    #[test]
    fn a_tax_credit_is_listed_under_its_kennzahl_but_left_out_of_the_total() {
        let (_dir, db) = open_year_with(&commuting_rules());
        finished(&db, "doc-a", "books", "2026-10-14", 4_690, 100);
        finished(&db, "doc-c", "commuting", "2026-10-15", 10_000, 100);
        finished(&db, "doc-e", "commuter-euro", "2026-10-16", 40_000, 100);

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(report.total, "146,90");
        assert_eq!(kz(&report, "718").copy, "100,00");
        assert_eq!(kz(&report, "916").copy, "400,00");
    }

    #[test]
    fn a_kennzahl_that_starts_hidden_is_left_out_while_empty_and_listed_with_an_entry() {
        let (_dir, db) = open_year_with(&commuting_rules());
        finished(&db, "doc-a", "books", "2026-10-14", 4_690, 100);
        let listed = |report: &Report| -> Vec<String> {
            report.kennzahlen.iter().map(|k| k.kz.clone()).collect()
        };

        let without = build(&db, 2026, exported()).unwrap();
        finished(&db, "doc-e", "commuter-euro", "2026-10-16", 40_000, 100);
        let with = build(&db, 2026, exported()).unwrap();

        assert_eq!(listed(&without), ["720"]);
        assert_eq!(listed(&with), ["916", "720"]);
    }

    #[test]
    fn kennzahlen_carry_their_tab_and_group_in_form_order() {
        let mut rules = commuting_rules();
        rules["items"].as_array_mut().unwrap().push(json!({
            "key": "misc", "kz": "999", "name": "Misc", "section": "main", "kind": "documents"
        }));
        let (_dir, db) = open_year_with(&rules);
        finished(&db, "doc-m", "misc", "2026-10-17", 3_000, 100);
        finished(&db, "doc-e", "commuter-euro", "2026-10-16", 40_000, 100);
        finished(&db, "doc-c", "commuting", "2026-10-15", 10_000, 100);
        finished(&db, "doc-a", "books", "2026-10-14", 4_690, 100);
        finished(&db, "doc-b", "phone", "2026-11-02", 12_000, 60);

        let report = build(&db, 2026, exported()).unwrap();

        let placed: Vec<(&str, &str, &str)> = report
            .kennzahlen
            .iter()
            .map(|k| (k.tab.as_str(), k.group.as_str(), k.kz.as_str()))
            .collect();
        let tab = "3 · Pendlerpauschale/-euro, Werbungskosten";
        let with = "Werbungskosten mit Anrechnung auf das Werbungskostenpauschale";
        assert_eq!(
            placed,
            [
                (tab, "Pendlerpauschale / Pendlereuro", "718"),
                (tab, "Pendlerpauschale / Pendlereuro", "916"),
                (tab, with, "720"),
                (tab, with, "721"),
                ("Weitere Kennzahlen", "", "999"),
            ]
        );
    }

    #[test]
    fn amounts_over_a_thousand_are_grouped_in_the_kennzahl_the_total_and_the_row() {
        let (_dir, db) = open_year();
        finished(&db, "doc-a", "books", "2026-10-14", 148_000, 100);

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(kz(&report, "720").copy, "1.480,00");
        assert_eq!(kz(&report, "720").rows[0].amount, "1.480,00");
        assert_eq!(report.total, "1.480,00");
    }

    #[test]
    fn a_year_without_entries_totals_zero() {
        let (_dir, db) = open_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(report.total, "0,00");
        assert!(report.kennzahlen.iter().all(|k| k.rows.is_empty()));
        assert!(report.receipts.is_empty());
    }

    #[test]
    fn the_report_carries_the_year_the_ruleset_the_state_and_why_it_was_made() {
        let (_dir, db) = open_year();

        let report = build(&db, 2026, closing()).unwrap();

        assert_eq!(
            (
                report.year,
                report.ruleset.as_str(),
                report.state,
                report.made
            ),
            (2026, "2026 v1", YearState::Open, closing())
        );
    }

    #[test]
    fn a_year_that_does_not_exist_is_not_found() {
        let (_dir, db) = open_year();

        let err = build(&db, 2031, exported()).unwrap_err();

        assert!(matches!(err, AppError::NotFound(_)), "{err:?}");
    }

    #[test]
    fn rows_of_a_kennzahl_are_listed_oldest_first_with_dates_as_day_month_year() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        let books: Vec<(&str, &str, &str)> = kz(&report, "720")
            .rows
            .iter()
            .map(|r| (r.date.as_str(), r.title.as_str(), r.amount.as_str()))
            .collect();
        assert_eq!(
            books,
            [
                ("05.02.2026", "doc-c", "20,00"),
                ("14.10.2026", "doc-a", "46,90")
            ]
        );
    }

    #[test]
    fn an_amount_of_the_whole_year_has_no_date_but_the_word_ganzjaehrig() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        let tips = &kz(&report, "722").rows[0];
        assert_eq!(
            (
                tips.date.as_str(),
                tips.title.as_str(),
                tips.amount.as_str()
            ),
            ("ganzjährig", "Print shop", "35,00")
        );
    }

    #[test]
    fn receipts_are_numbered_in_the_order_of_the_rows() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(
            proofs(&report, "720"),
            [Proof::Receipt(1), Proof::Receipt(2)]
        );
        assert_eq!(proofs(&report, "721"), [Proof::Receipt(3)]);
        let numbered: Vec<(u32, &str)> = report
            .receipts
            .iter()
            .map(|r| (r.number, r.kz.as_str()))
            .collect();
        assert_eq!(numbered, [(1, "720"), (2, "720"), (3, "721"), (4, "722")]);
        assert_eq!(
            report.receipts[0].source,
            ReceiptSource::Document("doc-c".into())
        );
        assert_eq!(
            report.receipts[1].source,
            ReceiptSource::Document("doc-a".into())
        );
    }

    #[test]
    fn a_receipt_is_titled_like_the_row_it_proves() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        let titles: Vec<&str> = report.receipts.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["doc-c", "doc-a", "doc-b", "Print shop"]);
    }

    #[test]
    fn an_amount_with_evidence_gets_a_receipt_pointing_at_its_pdf() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(proofs(&report, "722"), [Proof::Receipt(4)]);
        assert!(
            matches!(&report.receipts[3].source, ReceiptSource::Evidence(file) if file.ends_with(".pdf")),
            "{:?}",
            report.receipts[3]
        );
    }

    #[test]
    fn a_trip_needs_no_receipt() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(proofs(&report, "724"), [Proof::NotNeeded]);
        assert_eq!(kz(&report, "724").rows[0].amount, "6,00");
    }

    #[test]
    fn an_amount_still_missing_its_evidence_counts_nothing_and_is_left_out_of_the_kennzahlen() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert!(report.kennzahlen.iter().all(|k| k.kz != "727"));
        assert_eq!(report.total, "179,90");
        assert_eq!(report.receipts.len(), 4);
    }

    #[test]
    fn the_total_of_a_year_with_every_kind_of_row_is_what_counts() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(report.total, "179,90");
    }

    #[test]
    fn a_trips_detail_no_longer_starts_with_its_date() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        let trip = &kz(&report, "724").rows[0];
        assert_eq!(trip.detail, "10 km × 0,60 EUR");
    }

    #[test]
    fn the_report_reads_german_even_when_the_interface_is_english() {
        let (_dir, db) = rich_year();

        let report = crate::i18n::with_lang(Language::En, || build(&db, 2026, exported()).unwrap());

        assert_eq!(kz(&report, "722").rows[0].date, "ganzjährig");
        assert_eq!(kz(&report, "720").rows[0].date, "05.02.2026");
        assert_eq!(
            report.open,
            [
                "Exam fee · 80,00 EUR: Fees zählt, sobald der Nachweis angehängt ist",
                QUESTION_HOME_DAYS,
                QUESTION_PAUSCHALE
            ]
        );
    }

    #[test]
    fn an_exported_open_year_lists_what_is_still_open() {
        let (_dir, db) = two_documents_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(report.open, [QUESTION_HOME_DAYS, QUESTION_PAUSCHALE]);
    }

    #[test]
    fn the_snapshot_taken_on_closing_lists_nothing_as_open() {
        let (_dir, db) = two_documents_year();

        let report = build(&db, 2026, closing()).unwrap();

        assert!(report.open.is_empty(), "{:?}", report.open);
    }

    #[test]
    fn a_closed_year_lists_nothing_as_open() {
        let (dir, db) = two_documents_year();
        crate::year::close::close(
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

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(report.state, YearState::Closed);
        assert!(report.open.is_empty(), "{:?}", report.open);
    }

    #[test]
    fn an_answered_question_moves_from_the_open_points_to_the_answers_with_its_unit() {
        let (_dir, db) = two_documents_year();
        crate::year::answers::answer(
            &db,
            &ruleset(),
            2026,
            "telearbeitstage",
            "30",
            1,
            Source::Ui,
        )
        .unwrap();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(
            report.answers,
            [(
                "Telearbeitstage (Homeoffice days)".to_string(),
                "30 days".to_string()
            )]
        );
        assert_eq!(report.open, [QUESTION_PAUSCHALE]);
    }

    /// A finished document on "books", linked to `lines` (id, date, outflow cents), added newest first.
    fn linked_document(
        db: &Db,
        id: &str,
        share: i64,
        invoice: Option<(i64, &str)>,
        lines: &[(&str, &str, i64)],
    ) {
        linked_document_dated(db, id, lines[0].1, share, invoice, lines);
    }

    /// Like `linked_document`, with the document's own `pay_date`.
    fn linked_document_dated(
        db: &Db,
        id: &str,
        pay_date: &str,
        share: i64,
        invoice: Option<(i64, &str)>,
        lines: &[(&str, &str, i64)],
    ) {
        let rows: Vec<_> = lines
            .iter()
            .map(|(line, date, cents)| debit(line, date, -cents, "Lastschrift"))
            .collect();
        add_lines(db, &rows);
        add_document(db, id, |d| {
            d.item_key = Some("books".into());
            d.pay_date = Some(pay_date.into());
            d.work_share = share;
            if let Some((cents, currency)) = invoice {
                d.invoice_cents = Some(cents);
                d.invoice_currency = Some(currency.into());
            }
        });
        for (line, _, _) in lines {
            link(db, id, line);
        }
    }

    fn row_of<'a>(report: &'a Report, title: &str) -> &'a ReportRow {
        kz(report, "720")
            .rows
            .iter()
            .find(|r| r.title == title)
            .unwrap_or_else(|| panic!("no row {title}"))
    }

    fn payments_of(report: &Report, title: &str) -> Vec<ReportPayment> {
        row_of(report, title).payments.clone()
    }

    fn payment(date: &str, label: &'static str, amount: &str) -> ReportPayment {
        ReportPayment {
            date: date.into(),
            label,
            amount: amount.into(),
        }
    }

    #[test]
    fn a_document_paid_by_several_lines_lists_each_day_and_paid_amount_oldest_first() {
        let (_dir, db) = open_year();
        linked_document(
            &db,
            "doc-a",
            60,
            None,
            &[
                ("l-2", "2026-02-03", 15_000),
                ("l-1", "2026-01-03", 15_000),
                ("l-3", "2026-03-03", 123_456),
            ],
        );

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(
            payments_of(&report, "doc-a"),
            [
                payment("03.01.", "Zahlung", "150,00"),
                payment("03.02.", "Zahlung", "150,00"),
                payment("03.03.", "Zahlung", "1.234,56"),
            ]
        );
    }

    #[test]
    fn a_document_paid_through_lines_is_listed_under_its_own_date() {
        let (_dir, db) = open_year();
        linked_document_dated(
            &db,
            "doc-a",
            "2026-03-01",
            100,
            None,
            &[("l-1", "2026-03-15", 5_000), ("l-2", "2026-04-02", 2_000)],
        );

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(row_of(&report, "doc-a").date, "01.03.2026");
        assert_eq!(
            payments_of(&report, "doc-a"),
            [
                payment("15.03.", "Zahlung", "50,00"),
                payment("02.04.", "Zahlung", "20,00"),
            ]
        );
    }

    #[test]
    fn rows_are_ordered_by_the_document_date_not_by_the_first_line() {
        let (_dir, db) = open_year();
        add_lines(
            &db,
            &[
                debit("l-b", "2026-03-02", -1_000, "Lastschrift"),
                debit("l-a", "2026-05-10", -1_000, "Lastschrift"),
            ],
        );
        for (id, pay_date, line) in [
            ("doc-b", "2026-03-01", "l-b"),
            ("doc-a", "2026-02-01", "l-a"),
        ] {
            add_document(&db, id, |d| {
                d.item_key = Some("books".into());
                d.pay_date = Some(pay_date.into());
            });
            link(&db, id, line);
        }

        let report = build(&db, 2026, exported()).unwrap();

        let titles: Vec<_> = kz(&report, "720")
            .rows
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(titles, ["doc-a", "doc-b"]);
    }

    #[test]
    fn only_the_lines_of_the_year_are_listed_in_the_payments() {
        let (_dir, db) = open_year();
        linked_document(
            &db,
            "doc-a",
            100,
            None,
            &[
                ("l-1", "2026-12-30", 3_000),
                ("l-2", "2026-12-31", 2_000),
                ("l-3", "2027-01-02", 9_000),
            ],
        );

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(
            payments_of(&report, "doc-a"),
            [
                payment("30.12.", "Zahlung", "30,00"),
                payment("31.12.", "Zahlung", "20,00"),
            ]
        );
    }

    #[test]
    fn a_document_with_one_line_lists_that_payment_and_an_empty_detail() {
        for invoice in [None, Some((4_690, "EUR"))] {
            let (_dir, db) = open_year();
            linked_document(&db, "doc-a", 100, invoice, &[("l-1", "2026-02-03", 4_690)]);

            let report = build(&db, 2026, exported()).unwrap();

            assert_eq!(
                payments_of(&report, "doc-a"),
                [payment("03.02.", "Zahlung", "46,90")],
                "{invoice:?}"
            );
            assert_eq!(row_of(&report, "doc-a").detail, "", "{invoice:?}");
        }
    }

    #[test]
    fn a_line_that_gave_money_back_is_a_rueckzahlung_with_its_absolute_amount() {
        let (_dir, db) = open_year();
        linked_document(
            &db,
            "doc-a",
            100,
            None,
            &[("l-1", "2026-03-05", 5_000), ("l-2", "2026-04-02", -2_000)],
        );

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(
            payments_of(&report, "doc-a"),
            [
                payment("05.03.", "Zahlung", "50,00"),
                payment("02.04.", "Rückzahlung", "20,00"),
            ]
        );
    }

    #[test]
    fn a_document_without_linked_lines_has_no_payment_entries() {
        let (_dir, db) = two_documents_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert!(
            report
                .kennzahlen
                .iter()
                .flat_map(|k| &k.rows)
                .all(|r| r.payments.is_empty())
        );
    }

    #[test]
    fn the_detail_of_a_document_with_lines_names_only_the_foreign_invoice_and_the_work_share() {
        for (share, invoice, expected) in [
            (100, None, ""),
            (100, Some((12_000, "EUR")), ""),
            (100, Some((12_000, "USD")), "Rechnung 120,00 USD"),
            (60, None, "60 % beruflich"),
            (
                60,
                Some((12_000, "USD")),
                "Rechnung 120,00 USD · 60 % beruflich",
            ),
        ] {
            let (_dir, db) = open_year();
            linked_document(
                &db,
                "doc-a",
                share,
                invoice,
                &[("l-1", "2026-03-05", 11_142)],
            );

            let report = build(&db, 2026, exported()).unwrap();

            assert_eq!(
                row_of(&report, "doc-a").detail,
                expected,
                "{share} {invoice:?}"
            );
            assert_eq!(
                payments_of(&report, "doc-a"),
                [payment("05.03.", "Zahlung", "111,42")],
                "{share} {invoice:?}"
            );
        }
    }

    #[test]
    fn a_foreign_invoice_paid_in_parts_has_the_invoice_detail_and_every_payment() {
        let (_dir, db) = open_year();
        linked_document(
            &db,
            "doc-a",
            100,
            Some((12_000, "USD")),
            &[("l-1", "2026-03-05", 5_000), ("l-2", "2026-04-05", 6_142)],
        );

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(row_of(&report, "doc-a").detail, "Rechnung 120,00 USD");
        assert_eq!(
            payments_of(&report, "doc-a"),
            [
                payment("05.03.", "Zahlung", "50,00"),
                payment("05.04.", "Zahlung", "61,42"),
            ]
        );
    }

    #[test]
    fn rows_that_are_not_documents_have_no_payment_entries() {
        let (_dir, db) = rich_year();

        let report = build(&db, 2026, exported()).unwrap();

        assert_eq!(kz(&report, "722").rows[0].payments, []);
        assert_eq!(kz(&report, "724").rows[0].payments, []);
    }

    #[test]
    fn a_draft_is_marked_in_its_row_and_listed_as_open() {
        let (_dir, db) = open_year();
        add_document(&db, "doc-d", |d| {
            d.state = crate::documents::store::DocState::Draft;
            d.item_key = Some("books".into());
            d.pay_date = Some("2026-03-03".into());
            d.paid_cents = Some(1_000);
        });

        let report = build(&db, 2026, exported()).unwrap();

        assert!(kz(&report, "720").rows.iter().all(|r| r.draft));
        assert_eq!(kz(&report, "720").rows.len(), 1);
        assert_eq!(report.open.len(), 3, "{:?}", report.open);
    }
}

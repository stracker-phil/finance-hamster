//! The rough refund estimate on the tax year page (ADR 0065): what the Werbungskosten above the Pauschale give
//! back at the year's tariff. Every guess leans low, so the real refund is rather more than less.

use serde::Serialize;
use ts_rs::TS;

use super::facts::{Placed, eur};
use crate::db::Db;
use crate::error::AppResult;
use crate::payslips::{self, PayslipRow};
use crate::settings::NumberFormat;
use crate::taxrules::files;
use crate::taxrules::model::Ruleset;
use crate::taxrules::model::items::{Counts, ItemKind};
use crate::taxrules::model::rates::IncomeTax;

/// The only section the Werbungskostenpauschale covers.
const WERBUNGSKOSTEN: &str = "werbungskosten";

/// The estimate is rounded down to €10.
const STEP: i64 = 1_000;

/// The income in the basis is rounded down to €100.
const INCOME_STEP: i64 = 10_000;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct RefundEstimate {
    /// `Rough refund estimate: about €520.00`.
    pub line: String,
    /// What the estimate rests on and what it leaves out.
    pub basis: String,
}

/// None while the year has no tariff, in its rules or built in.
pub fn refund(
    db: &Db,
    year: i32,
    ruleset: &Ruleset,
    placed: &[Placed],
    format: NumberFormat,
) -> AppResult<Option<RefundEstimate>> {
    let Some(tariff) = tariff(ruleset, year) else {
        return Ok(None);
    };
    let (annual, this_year, year_before) = db.read(|c| {
        Ok((
            payslips::annual(c, year)?,
            payslips::monthly(c, year)?,
            payslips::monthly(c, year - 1)?,
        ))
    })?;
    // The L16 gives the year's values when it has them (ADR 0067).
    let income = annual
        .and_then(|a| {
            Some(Income::Annual {
                gross: a.gross?,
                social: a.social?,
                year,
            })
        })
        .or_else(|| monthly_income(&this_year).map(|monthly| Income::Months { monthly, year }))
        .or_else(|| {
            monthly_income(&year_before).map(|monthly| Income::Months {
                monthly,
                year: year - 1,
            })
        });
    Ok(Some(estimate(
        &tariff,
        pauschale(ruleset),
        claimed(ruleset, placed),
        income,
        format,
    )))
}

/// The year's own tariff, else the built-in one of that year (an owner's version may predate it).
fn tariff(ruleset: &Ruleset, year: i32) -> Option<IncomeTax> {
    ruleset.rates.income_tax.clone().or_else(|| {
        let builtin: Ruleset = serde_json::from_str(files::bundled(year)?).ok()?;
        builtin.rates.income_tax
    })
}

fn pauschale(ruleset: &Ruleset) -> i64 {
    ruleset.settings.werbungskostenpauschale.map_or(0, |p| p.0)
}

/// What the owner claims, by how it counts (ADR 0108).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Claimed {
    /// Werbungskosten, which the Pauschale covers up to its amount.
    pub werbungskosten: i64,
    /// Lowers the income on top of the Pauschale: the Pendlerpauschale.
    pub besides_pauschale: i64,
    /// Lowers the tax itself: the Pendlereuro.
    pub tax_credit: i64,
}

/// The amounts the owner claims; amounts others report already count in payroll.
fn claimed(ruleset: &Ruleset, placed: &[Placed]) -> Claimed {
    let mut sums = Claimed::default();
    for p in placed {
        let Some(item) = ruleset.items.iter().find(|i| {
            i.key == p.item && i.section == WERBUNGSKOSTEN && i.kind != ItemKind::ReportedByOthers
        }) else {
            continue;
        };
        let bucket = match item.counts {
            Counts::Werbungskosten => &mut sums.werbungskosten,
            Counts::BesidesPauschale => &mut sums.besides_pauschale,
            Counts::TaxCredit => &mut sums.tax_credit,
        };
        *bucket += p.cents;
    }
    sums
}

/// The month taxed at the tariff, from payslips with Brutto and SV: the lower middle value, so a month with
/// the 13th or 14th salary never raises it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonthlyIncome {
    pub cents: i64,
    pub payslips: usize,
}

pub fn monthly_income(rows: &[PayslipRow]) -> Option<MonthlyIncome> {
    let mut months: Vec<i64> = rows
        .iter()
        .filter_map(|p| Some(p.gross? - p.social?))
        .collect();
    months.sort_unstable();
    let middle = *months.get(months.len().checked_sub(1)? / 2)?;
    Some(MonthlyIncome {
        cents: middle,
        payslips: months.len(),
    })
}

/// Where the income taxed at the tariff comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Income {
    /// The lower middle month of the monthly payslips of `year`.
    Months { monthly: MonthlyIncome, year: i32 },
    /// Brutto and SV of the annual payslip (L16) of `year`.
    Annual { gross: i64, social: i64, year: i32 },
}

impl Income {
    /// The year's income taxed at the tariff, before the Pauschale: 12 of the 14 salaries, since the 13th and
    /// 14th are taxed apart.
    fn yearly(&self) -> i64 {
        match self {
            Income::Months { monthly, .. } => 12 * monthly.cents,
            Income::Annual { gross, social, .. } => (gross - social) * 12 / 14,
        }
    }

    /// How the income was worked out, for the basis.
    fn source(&self) -> String {
        match *self {
            Income::Months { monthly, year } => {
                let count = monthly.payslips;
                let payslips = crate::tr_plural!(
                    count,
                    "1 payslip",
                    "{count} payslips",
                    "1 Lohnzettel",
                    "{count} Lohnzetteln"
                );
                crate::tr!(
                    "12 × the middle month of {payslips} of {year}, without the 13th and 14th salary",
                    "12 × der mittlere Monat aus {payslips} von {year}, ohne 13. und 14. Gehalt"
                )
            }
            Income::Annual { year, .. } => crate::tr!(
                "12/14 of Brutto minus SV on the L16 of {year}, without the 13th and 14th salary",
                "12/14 von Brutto minus SV am L16 von {year}, ohne 13. und 14. Gehalt"
            ),
        }
    }
}

/// The estimate for what the owner claims.
pub fn estimate(
    tariff: &IncomeTax,
    pauschale: i64,
    claimed: Claimed,
    income: Option<Income>,
    format: NumberFormat,
) -> RefundEstimate {
    let above = claimed.werbungskosten - pauschale;
    let pauschale_text = eur(pauschale, format);
    if above <= 0 && claimed.besides_pauschale <= 0 && claimed.tax_credit <= 0 {
        return RefundEstimate {
            line: crate::tr!(
                "Rough refund estimate: {}",
                "Grob geschätzte Gutschrift: {}",
                eur(0, format)
            ),
            basis: crate::tr!(
                "The Werbungskosten don't go above the {pauschale_text} Pauschale, which payroll already counts.",
                "Die Werbungskosten liegen nicht über der Pauschale von {pauschale_text}, die die Lohnverrechnung schon berücksichtigt."
            ),
        };
    }
    let Some(income) = income else {
        return RefundEstimate {
            line: crate::tr!(
                "Rough refund estimate: needs a payslip",
                "Grob geschätzte Gutschrift: braucht einen Lohnzettel"
            ),
            basis: crate::tr!(
                "Enter a payslip with Brutto and SV to estimate what the Werbungskosten give back.",
                "Trag einen Lohnzettel mit Brutto und SV ein, um zu schätzen, was die Werbungskosten zurückbringen."
            ),
        };
    };
    // Payroll already subtracts the Pauschale; the 13th and 14th salary are taxed apart from the tariff.
    let taxable = (income.yearly() - pauschale).max(0);
    let lowered = (taxable - above.max(0) - claimed.besides_pauschale.max(0)).max(0);
    // A tax credit lowers the tax at most to 0; leaning low, no refund beyond the tax is assumed.
    let tax_after = (tax(tariff, lowered) - claimed.tax_credit.max(0)).max(0);
    let refund = round_down(tax(tariff, taxable) - tax_after);
    let income_text = eur(taxable / INCOME_STEP * INCOME_STEP, format);
    let source = income.source();
    let claims = claims_text(above, &pauschale_text, claimed, format);
    RefundEstimate {
        line: crate::tr!(
            "Rough refund estimate: about {}",
            "Grob geschätzte Gutschrift: etwa {}",
            eur(refund, format)
        ),
        basis: crate::tr!(
            "{claims}, on about {income_text} taxable income ({source}). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions.",
            "{claims}, bei etwa {income_text} steuerpflichtigem Einkommen ({source}). Abgerundet; ohne Familienbonus, Sonderausgaben und andere Abzüge."
        ),
    }
}

/// What the estimate counts, for its basis: `€80.00 above the €132.00 Pauschale, €600.00 off the tax`.
fn claims_text(above: i64, pauschale_text: &str, claimed: Claimed, format: NumberFormat) -> String {
    let mut parts = Vec::new();
    if above > 0 {
        let above_text = eur(above, format);
        parts.push(crate::tr!(
            "{above_text} above the {pauschale_text} Pauschale",
            "{above_text} über der Pauschale von {pauschale_text}"
        ));
    }
    if claimed.besides_pauschale > 0 {
        let amount = eur(claimed.besides_pauschale, format);
        parts.push(crate::tr!(
            "{amount} beside the Pauschale",
            "{amount} neben der Pauschale"
        ));
    }
    if claimed.tax_credit > 0 {
        let amount = eur(claimed.tax_credit, format);
        parts.push(crate::tr!(
            "{amount} off the tax",
            "{amount} direkt von der Steuer"
        ));
    }
    parts.join(", ")
}

/// The income tax on `income` a year after the Verkehrsabsetzbetrag, never below 0.
pub fn tax(tariff: &IncomeTax, income: i64) -> i64 {
    let mut lower = 0;
    let mut tax = 0;
    for bracket in &tariff.brackets {
        let upper = bracket.up_to.map_or(i64::MAX, |c| c.0);
        if income > lower {
            tax += (income.min(upper) - lower) * i64::from(bracket.percent) / 100;
        }
        lower = upper;
    }
    (tax - tariff.verkehrsabsetzbetrag.0).max(0)
}

fn round_down(cents: i64) -> i64 {
    cents.max(0) / STEP * STEP
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::date::DateOrder;
    use crate::settings::Language;
    use crate::test_support::rules::{minimal_rules, set};
    use crate::year::page::{RowKind, YearPage, YearRow, page};
    use crate::year::tests::{add_document, insert, open_year_with};

    const FORMAT: NumberFormat = NumberFormat::DotDecimal;

    /// Two bracket borders at €1,000 and €2,000, 0/10/20 percent and a Verkehrsabsetzbetrag of €50.
    fn simple_tariff() -> IncomeTax {
        serde_json::from_value(json!({
            "brackets": [
                { "upTo": 1000.0, "percent": 0 },
                { "upTo": 2000.0, "percent": 10 },
                { "percent": 20 }
            ],
            "verkehrsabsetzbetrag": 50.0
        }))
        .unwrap()
    }

    fn tariff_2026() -> IncomeTax {
        serde_json::from_value(json!({
            "brackets": [
                { "upTo": 13539.0, "percent": 0 },
                { "upTo": 21992.0, "percent": 20 },
                { "upTo": 36458.0, "percent": 30 },
                { "upTo": 70365.0, "percent": 40 },
                { "upTo": 104859.0, "percent": 48 },
                { "upTo": 1000000.0, "percent": 50 },
                { "percent": 55 }
            ],
            "verkehrsabsetzbetrag": 496.0
        }))
        .unwrap()
    }

    fn slip(year: i32, month: u32, gross: Option<i64>, social: Option<i64>) -> PayslipRow {
        PayslipRow {
            id: format!("slip-{year}-{month}"),
            year,
            month,
            file: None,
            file_hash: None,
            gross,
            social,
            tax: None,
            net: None,
            payout: None,
            home_office_days: None,
            note: String::new(),
            created_at: 1,
        }
    }

    fn slips(year: i32, months: u32, gross: i64, social: i64) -> Vec<PayslipRow> {
        (1..=months)
            .map(|m| slip(year, m, Some(gross), Some(social)))
            .collect()
    }

    fn monthly(cents: i64, payslips: usize) -> MonthlyIncome {
        MonthlyIncome { cents, payslips }
    }

    fn months(cents: i64, payslips: usize, year: i32) -> Option<Income> {
        Some(Income::Months {
            monthly: monthly(cents, payslips),
            year,
        })
    }

    fn annual_income(gross: i64, social: i64, year: i32) -> Option<Income> {
        Some(Income::Annual {
            gross,
            social,
            year,
        })
    }

    fn estimated(
        tariff: &IncomeTax,
        pauschale: i64,
        claimed: i64,
        income: Option<Income>,
    ) -> RefundEstimate {
        let claimed = Claimed {
            werbungskosten: claimed,
            ..Claimed::default()
        };
        estimate(tariff, pauschale, claimed, income, FORMAT)
    }

    fn estimated_claiming(claimed: Claimed, income: Option<Income>) -> RefundEstimate {
        estimate(&simple_tariff(), 10_000, claimed, income, FORMAT)
    }

    fn claim(werbungskosten: i64, besides_pauschale: i64, tax_credit: i64) -> Claimed {
        Claimed {
            werbungskosten,
            besides_pauschale,
            tax_credit,
        }
    }

    /// The basis for three payslips of 2026 at €2,900.00 taxable income, after the `claims` text.
    fn basis_of(claims: &str) -> String {
        format!(
            "{claims}, on about €2,900.00 taxable income (12 × the middle month of 3 payslips of 2026, without the 13th and 14th salary). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions."
        )
    }

    fn annual_basis(above: &str, pauschale: &str, income: &str, from: i32) -> String {
        format!(
            "{above} above the {pauschale} Pauschale, on about {income} taxable income (12/14 of Brutto minus SV on the L16 of {from}, without the 13th and 14th salary). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions."
        )
    }

    fn basis(above: &str, pauschale: &str, income: &str, count: usize, from: i32) -> String {
        format!(
            "{above} above the {pauschale} Pauschale, on about {income} taxable income (12 × the middle month of {count} payslips of {from}, without the 13th and 14th salary). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions."
        )
    }

    #[test]
    fn income_below_the_first_bracket_is_not_taxed() {
        for income in [-100_00, 0, 1_000, 13_539_00] {
            assert_eq!(tax(&tariff_2026(), income), 0, "{income}");
        }
    }

    #[test]
    fn the_verkehrsabsetzbetrag_swallows_the_first_taxed_euros() {
        for (income, expected) in [(16_019_00, 0), (16_020_00, 20)] {
            assert_eq!(tax(&tariff_2026(), income), expected, "{income}");
        }
    }

    #[test]
    fn each_slice_of_income_is_taxed_at_its_own_bracket_rate() {
        for (income, expected) in [
            (20_000_00, 79_620),
            (30_000_00, 359_700),
            (1_100_000_00, 53_822_482),
        ] {
            assert_eq!(tax(&tariff_2026(), income), expected, "{income}");
        }
    }

    #[test]
    fn a_simple_tariff_is_progressive_and_never_below_zero() {
        for (income, expected) in [
            (0, 0),
            (1_000_00, 0),
            (1_500_00, 0),
            (2_000_00, 5_000),
            (3_000_00, 25_000),
        ] {
            assert_eq!(tax(&simple_tariff(), income), expected, "{income}");
        }
    }

    #[test]
    fn the_monthly_income_is_the_middle_of_brutto_minus_sv() {
        let rows = vec![
            slip(2026, 1, Some(300_000), Some(50_000)),
            slip(2026, 2, Some(100_000), Some(20_000)),
            slip(2026, 3, Some(200_000), Some(30_000)),
        ];

        assert_eq!(monthly_income(&rows), Some(monthly(170_000, 3)));
    }

    #[test]
    fn an_even_count_takes_the_lower_middle_month() {
        let rows: Vec<PayslipRow> = [100_000, 400_000, 200_000, 300_000]
            .iter()
            .enumerate()
            .map(|(i, net)| slip(2026, i as u32 + 1, Some(net + 10_000), Some(10_000)))
            .collect();

        assert_eq!(monthly_income(&rows), Some(monthly(200_000, 4)));
    }

    #[test]
    fn months_with_a_13th_or_14th_salary_do_not_raise_the_income() {
        let mut rows = slips(2026, 12, 250_000, 50_000);
        rows[5].gross = Some(450_000);
        rows[10].gross = Some(450_000);

        assert_eq!(monthly_income(&rows), Some(monthly(200_000, 12)));
    }

    #[test]
    fn payslips_missing_brutto_or_sv_are_skipped_and_not_counted() {
        let rows = vec![
            slip(2026, 1, Some(250_000), Some(50_000)),
            slip(2026, 2, None, Some(50_000)),
            slip(2026, 3, Some(250_000), None),
            slip(2026, 4, None, None),
            slip(2026, 5, Some(350_000), Some(50_000)),
        ];

        assert_eq!(monthly_income(&rows), Some(monthly(200_000, 2)));
    }

    #[test]
    fn without_a_payslip_that_has_both_values_there_is_no_monthly_income() {
        assert_eq!(monthly_income(&[]), None);
        assert_eq!(
            monthly_income(&[slip(2026, 1, None, Some(1)), slip(2026, 2, Some(1), None)]),
            None
        );
    }

    #[test]
    fn werbungskosten_up_to_the_pauschale_estimate_zero_whatever_the_income() {
        for (claimed, income) in [
            (0, None),
            (6_000, None),
            (10_000, None),
            (10_000, months(250_000, 3, 2026)),
            (10_000, annual_income(4_000_00, 500_00, 2026)),
        ] {
            assert_eq!(
                estimated(&simple_tariff(), 10_000, claimed, income),
                RefundEstimate {
                    line: "Rough refund estimate: €0.00".into(),
                    basis: "The Werbungskosten don't go above the €100.00 Pauschale, which payroll already counts."
                        .into(),
                },
                "{claimed}"
            );
        }
    }

    #[test]
    fn the_zero_estimate_reads_in_german_when_the_language_is_german() {
        let result = crate::i18n::with_lang(Language::De, || {
            estimated(&simple_tariff(), 10_000, 5_000, None)
        });

        assert_eq!(
            result,
            RefundEstimate {
                line: "Grob geschätzte Gutschrift: €0.00".into(),
                basis: "Die Werbungskosten liegen nicht über der Pauschale von €100.00, die die Lohnverrechnung schon berücksichtigt."
                    .into(),
            }
        );
    }

    #[test]
    fn werbungskosten_above_the_pauschale_without_a_payslip_ask_for_one() {
        assert_eq!(
            estimated(&simple_tariff(), 10_000, 10_001, None),
            RefundEstimate {
                line: "Rough refund estimate: needs a payslip".into(),
                basis: "Enter a payslip with Brutto and SV to estimate what the Werbungskosten give back."
                    .into(),
            }
        );
    }

    #[test]
    fn the_request_for_a_payslip_reads_in_german_when_the_language_is_german() {
        let result = crate::i18n::with_lang(Language::De, || {
            estimated(&simple_tariff(), 10_000, 10_001, None)
        });

        assert_eq!(
            result,
            RefundEstimate {
                line: "Grob geschätzte Gutschrift: braucht einen Lohnzettel".into(),
                basis: "Trag einen Lohnzettel mit Brutto und SV ein, um zu schätzen, was die Werbungskosten zurückbringen."
                    .into(),
            }
        );
    }

    #[test]
    fn an_excess_inside_one_bracket_gives_back_its_rate_of_the_excess() {
        // Taxable €2,904.44 stays above the €2,000 border: 20 % of €500.00.
        let result = estimated(&simple_tariff(), 10_000, 60_000, months(25_037, 3, 2026));

        assert_eq!(result.line, "Rough refund estimate: about €100.00");
    }

    #[test]
    fn an_excess_crossing_a_bracket_border_is_taxed_slice_by_slice_and_rounded_down_to_ten_euros() {
        // Tax on €2,904.44 is €230.88, on €1,801.44 it is €30.14: the difference of €200.74 gives €200.00.
        let result = estimated(&simple_tariff(), 10_000, 120_300, months(25_037, 3, 2026));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €200.00".into(),
                basis: basis("€1,103.00", "€100.00", "€2,900.00", 3, 2026),
            }
        );
    }

    #[test]
    fn a_lower_income_limits_the_refund_to_the_tax_there_is() {
        // Taxable €1,700 pay €20.00; the excess of €1,200 would take it to 0, so only €20.00 can come back.
        let result = estimated(&simple_tariff(), 10_000, 130_000, months(15_000, 4, 2025));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €20.00".into(),
                basis: basis("€1,200.00", "€100.00", "€1,700.00", 4, 2025),
            }
        );
    }

    #[test]
    fn an_income_without_any_tax_estimates_zero_after_the_excess_too() {
        let result = estimated(&simple_tariff(), 10_000, 130_000, months(10_000, 3, 2026));

        assert_eq!(result.line, "Rough refund estimate: about €0.00");
    }

    #[test]
    fn the_basis_rounds_the_income_down_to_whole_hundreds() {
        let result = estimated(&simple_tariff(), 10_000, 120_300, months(25_037, 12, 2026));

        assert_eq!(
            result.basis,
            basis("€1,103.00", "€100.00", "€2,900.00", 12, 2026)
        );
    }

    #[test]
    fn a_single_payslip_is_named_in_the_singular() {
        let income = months(25_037, 1, 2026);
        let english = estimated(&simple_tariff(), 10_000, 120_300, income);
        let german = crate::i18n::with_lang(Language::De, || {
            estimated(&simple_tariff(), 10_000, 120_300, income)
        });

        assert_eq!(
            english.basis,
            "€1,103.00 above the €100.00 Pauschale, on about €2,900.00 taxable income (12 × the middle month of 1 payslip of 2026, without the 13th and 14th salary). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions."
        );
        assert_eq!(
            german.basis,
            "€1,103.00 über der Pauschale von €100.00, bei etwa €2,900.00 steuerpflichtigem Einkommen (12 × der mittlere Monat aus 1 Lohnzettel von 2026, ohne 13. und 14. Gehalt). Abgerundet; ohne Familienbonus, Sonderausgaben und andere Abzüge."
        );
    }

    #[test]
    fn several_payslips_are_named_in_the_plural_in_german() {
        let german = crate::i18n::with_lang(Language::De, || {
            estimated(&simple_tariff(), 10_000, 120_300, months(25_037, 3, 2026))
        });

        assert_eq!(
            german.basis,
            "€1,103.00 über der Pauschale von €100.00, bei etwa €2,900.00 steuerpflichtigem Einkommen (12 × der mittlere Monat aus 3 Lohnzetteln von 2026, ohne 13. und 14. Gehalt). Abgerundet; ohne Familienbonus, Sonderausgaben und andere Abzüge."
        );
    }

    #[test]
    fn an_annual_income_is_twelve_fourteenths_of_brutto_minus_sv_before_the_pauschale() {
        // (€4,000.00 − €500.00) × 12/14 = €3,000.00; less the Pauschale €2,900.00 taxable, as for monthly €250.37.
        let result = estimated(
            &simple_tariff(),
            10_000,
            120_300,
            annual_income(4_000_00, 500_00, 2026),
        );

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €200.00".into(),
                basis: annual_basis("€1,103.00", "€100.00", "€2,900.00", 2026),
            }
        );
    }

    #[test]
    fn the_annual_income_is_cut_to_whole_cents_before_the_hundred_euro_rounding() {
        for (brutto_minus_sv, income) in [(350_000, "€2,900.00"), (349_999, "€2,800.00")] {
            let result = estimated(
                &simple_tariff(),
                10_000,
                120_300,
                annual_income(brutto_minus_sv + 50_000, 50_000, 2026),
            );

            assert_eq!(
                result.basis,
                annual_basis("€1,103.00", "€100.00", income, 2026),
                "{brutto_minus_sv}"
            );
        }
    }

    #[test]
    fn a_lower_annual_income_limits_the_refund_to_the_tax_there_is() {
        // (€2,000.00 − €0.00) × 12/14 = €1,714.28; less €100.00 taxable €1,614.28 pay €11.42.
        let result = estimated(
            &simple_tariff(),
            10_000,
            130_000,
            annual_income(2_000_00, 0, 2025),
        );

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €10.00".into(),
                basis: annual_basis("€1,200.00", "€100.00", "€1,600.00", 2025),
            }
        );
    }

    #[test]
    fn the_annual_basis_reads_in_german() {
        let result = crate::i18n::with_lang(Language::De, || {
            estimated(
                &simple_tariff(),
                10_000,
                120_300,
                annual_income(4_000_00, 500_00, 2026),
            )
        });

        assert_eq!(
            result,
            RefundEstimate {
                line: "Grob geschätzte Gutschrift: etwa €200.00".into(),
                basis: "€1,103.00 über der Pauschale von €100.00, bei etwa €2,900.00 steuerpflichtigem Einkommen (12/14 von Brutto minus SV am L16 von 2026, ohne 13. und 14. Gehalt). Abgerundet; ohne Familienbonus, Sonderausgaben und andere Abzüge."
                    .into(),
            }
        );
    }

    #[test]
    fn a_refund_estimate_serializes_with_line_and_basis() {
        let result = RefundEstimate {
            line: "Line".into(),
            basis: "Basis".into(),
        };

        assert_eq!(
            serde_json::to_value(&result).unwrap(),
            json!({ "line": "Line", "basis": "Basis" })
        );
    }

    #[test]
    fn an_amount_beside_the_pauschale_lowers_the_income_on_top_of_the_pauschale() {
        // Tax on €2,904.44 is €230.88, on €2,304.44 it is €110.88: the difference of €120.00.
        let result = estimated_claiming(claim(0, 60_000, 0), months(25_037, 3, 2026));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €120.00".into(),
                basis: basis_of("€600.00 beside the Pauschale"),
            }
        );
    }

    #[test]
    fn an_amount_beside_the_pauschale_counts_even_when_the_werbungskosten_stay_under_it() {
        let result = estimated_claiming(claim(5_000, 60_000, 0), months(25_037, 3, 2026));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €120.00".into(),
                basis: basis_of("€600.00 beside the Pauschale"),
            }
        );
    }

    #[test]
    fn a_tax_credit_is_taken_off_the_tax_itself() {
        let result = estimated_claiming(claim(0, 0, 5_000), months(25_037, 3, 2026));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €50.00".into(),
                basis: basis_of("€50.00 off the tax"),
            }
        );
    }

    #[test]
    fn a_tax_credit_gives_back_at_most_the_tax_there_is() {
        let result = estimated_claiming(claim(0, 0, 100_000), months(25_037, 3, 2026));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €230.00".into(),
                basis: basis_of("€1,000.00 off the tax"),
            }
        );
    }

    #[test]
    fn a_tax_credit_comes_off_the_tax_that_is_left_after_the_lowered_income() {
        // Werbungskosten and the amount beside the Pauschale leave €30.44 of tax; the €20.00 credit comes off that.
        let result = estimated_claiming(claim(60_000, 60_000, 2_000), months(25_037, 3, 2026));

        assert_eq!(
            result,
            RefundEstimate {
                line: "Rough refund estimate: about €220.00".into(),
                basis: basis_of(
                    "€500.00 above the €100.00 Pauschale, €600.00 beside the Pauschale, €20.00 off the tax"
                ),
            }
        );
    }

    #[test]
    fn a_tax_credit_beyond_the_tax_left_never_makes_the_tax_negative() {
        // The lowered income leaves €30.44 of tax; a €500.00 credit takes it to 0, not below, so €230.88 come back.
        let result = estimated_claiming(claim(60_000, 60_000, 50_000), months(25_037, 3, 2026));

        assert_eq!(result.line, "Rough refund estimate: about €230.00");
    }

    #[test]
    fn the_buckets_each_name_only_what_is_claimed_in_order() {
        for (claimed, claims) in [
            (claim(60_000, 0, 0), "€500.00 above the €100.00 Pauschale"),
            (
                claim(60_000, 30_000, 0),
                "€500.00 above the €100.00 Pauschale, €300.00 beside the Pauschale",
            ),
            (
                claim(60_000, 0, 1_000),
                "€500.00 above the €100.00 Pauschale, €10.00 off the tax",
            ),
            (
                claim(0, 30_000, 1_000),
                "€300.00 beside the Pauschale, €10.00 off the tax",
            ),
        ] {
            let result = estimated_claiming(claimed, months(25_037, 3, 2026));

            assert_eq!(result.basis, basis_of(claims), "{claimed:?}");
        }
    }

    #[test]
    fn a_claim_beside_the_pauschale_or_off_the_tax_asks_for_a_payslip_like_any_other() {
        for claimed in [claim(0, 1, 0), claim(0, 0, 1), claim(5_000, 1, 1)] {
            assert_eq!(
                estimated_claiming(claimed, None).line,
                "Rough refund estimate: needs a payslip",
                "{claimed:?}"
            );
        }
    }

    #[test]
    fn nothing_above_beside_or_off_the_tax_estimates_zero_whatever_the_income() {
        for claimed in [
            claim(0, 0, 0),
            claim(10_000, 0, 0),
            claim(5_000, -100, 0),
            claim(10_000, 0, -100),
        ] {
            assert_eq!(
                estimated_claiming(claimed, months(25_037, 3, 2026)),
                RefundEstimate {
                    line: "Rough refund estimate: €0.00".into(),
                    basis: "The Werbungskosten don't go above the €100.00 Pauschale, which payroll already counts."
                        .into(),
                },
                "{claimed:?}"
            );
        }
    }

    #[test]
    fn the_buckets_read_in_german_when_the_language_is_german() {
        let result = crate::i18n::with_lang(Language::De, || {
            estimated_claiming(claim(60_000, 60_000, 2_000), months(25_037, 3, 2026))
        });

        assert_eq!(
            result,
            RefundEstimate {
                line: "Grob geschätzte Gutschrift: etwa €220.00".into(),
                basis: "€500.00 über der Pauschale von €100.00, €600.00 neben der Pauschale, €20.00 direkt von der Steuer, bei etwa €2,900.00 steuerpflichtigem Einkommen (12 × der mittlere Monat aus 3 Lohnzetteln von 2026, ohne 13. und 14. Gehalt). Abgerundet; ohne Familienbonus, Sonderausgaben und andere Abzüge."
                    .into(),
            }
        );
    }

    /// 2026: a Werbungskosten section with books, an item others report and a section of gifts; Pauschale €132.
    fn rules() -> Value {
        let mut rules = minimal_rules(2026);
        set(
            &mut rules,
            "/settings/werbungskostenpauschale",
            json!(132.0),
        );
        set(
            &mut rules,
            "/sections",
            json!([
                { "id": "werbungskosten", "name": "Werbungskosten" },
                { "id": "other", "name": "Other" }
            ]),
        );
        set(
            &mut rules,
            "/items",
            json!([
                {
                    "key": "books", "kz": "720", "name": "Books", "section": "werbungskosten",
                    "kind": "documents"
                },
                {
                    "key": "employer", "kz": "726", "name": "Employer", "section": "werbungskosten",
                    "kind": "reportedByOthers"
                },
                {
                    "key": "gifts", "kz": "730", "name": "Gifts", "section": "other",
                    "kind": "documents"
                }
            ]),
        );
        rules
    }

    fn add_slips(db: &Db, rows: &[PayslipRow]) {
        for row in rows {
            insert(db, payslips::PAYSLIPS, row);
        }
    }

    fn books_for(db: &Db, cents: i64) {
        add_document(db, "doc-books", |d| {
            d.item_key = Some("books".into());
            d.pay_date = Some("2026-03-03".into());
            d.paid_cents = Some(cents);
        });
    }

    fn year_page(db: &Db) -> YearPage {
        page(db, 2026, "", FORMAT, DateOrder::DayFirst).unwrap()
    }

    fn placed(item: &str, cents: i64) -> Placed {
        Placed {
            item: item.into(),
            date: Some("2026-03-03".into()),
            cents,
            row: YearRow {
                id: item.into(),
                kind: RowKind::Amount,
                title: item.into(),
                detail: String::new(),
                amount: String::new(),
                draft: false,
                carried_from: None,
                kz: "720".into(),
                attach: false,
            },
        }
    }

    /// €1,000.00 above the Pauschale on monthly €2,000.00 at the 2026 tariff: tax €1,757.40 less €1,457.40.
    fn three_hundred_euros(count: usize, from: i32) -> RefundEstimate {
        RefundEstimate {
            line: "Rough refund estimate: about €300.00".into(),
            basis: basis("€1,000.00", "€132.00", "€23,800.00", count, from),
        }
    }

    #[test]
    fn the_page_estimates_with_the_built_in_tariff_and_the_payslips_of_the_year() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros(3, 2026))
        );
    }

    #[test]
    fn the_page_serializes_its_estimate_as_refund_estimate() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));

        let shown = serde_json::to_value(year_page(&db)).unwrap();

        let three_hundred = three_hundred_euros(3, 2026);
        assert_eq!(
            shown["refundEstimate"],
            json!({ "line": three_hundred.line, "basis": three_hundred.basis })
        );
    }

    #[test]
    fn the_page_asks_for_a_payslip_when_neither_year_has_one() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);

        assert_eq!(
            year_page(&db).refund_estimate.unwrap().line,
            "Rough refund estimate: needs a payslip"
        );
    }

    #[test]
    fn the_payslips_of_the_year_before_stand_in_when_the_year_has_none() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &slips(2025, 3, 230_000, 30_000));

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros(3, 2025))
        );
    }

    #[test]
    fn the_payslips_of_the_year_before_stand_in_when_those_of_the_year_lack_brutto() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &[slip(2026, 1, None, Some(30_000))]);
        add_slips(&db, &slips(2025, 3, 230_000, 30_000));

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros(3, 2025))
        );
    }

    #[test]
    fn the_payslips_of_the_year_win_over_those_of_the_year_before() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));
        add_slips(&db, &slips(2025, 5, 130_000, 30_000));

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros(3, 2026))
        );
    }

    /// The same €300.00 as `three_hundred_euros`, from an L16 whose Brutto minus SV is €28,000.00.
    fn three_hundred_euros_from_l16(from: i32) -> RefundEstimate {
        RefundEstimate {
            line: "Rough refund estimate: about €300.00".into(),
            basis: annual_basis("€1,000.00", "€132.00", "€23,800.00", from),
        }
    }

    fn l16(year: i32, gross: Option<i64>, social: Option<i64>) -> PayslipRow {
        slip(year, 13, gross, social)
    }

    #[test]
    fn the_page_estimates_from_the_annual_payslip_alone() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &[l16(2026, Some(3_300_000), Some(500_000))]);

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros_from_l16(2026))
        );
    }

    #[test]
    fn the_annual_payslip_wins_over_the_monthly_payslips() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &slips(2026, 3, 130_000, 30_000));
        add_slips(&db, &[l16(2026, Some(3_300_000), Some(500_000))]);

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros_from_l16(2026))
        );
    }

    #[test]
    fn an_annual_payslip_without_brutto_or_sv_falls_back_to_the_months() {
        for (gross, social) in [(Some(3_300_000), None), (None, Some(500_000)), (None, None)] {
            let (_dir, db) = open_year_with(&rules());
            books_for(&db, 113_200);
            add_slips(&db, &slips(2026, 3, 230_000, 30_000));
            add_slips(&db, &[l16(2026, gross, social)]);

            assert_eq!(
                year_page(&db).refund_estimate,
                Some(three_hundred_euros(3, 2026)),
                "{gross:?} {social:?}"
            );
        }
    }

    #[test]
    fn an_annual_payslip_without_brutto_or_sv_and_no_months_asks_for_a_payslip() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &[l16(2026, Some(3_300_000), None)]);

        assert_eq!(
            year_page(&db).refund_estimate.unwrap().line,
            "Rough refund estimate: needs a payslip"
        );
    }

    #[test]
    fn the_annual_payslip_of_the_year_before_is_not_one_of_its_months() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &slips(2025, 3, 230_000, 30_000));
        add_slips(&db, &[l16(2025, Some(100), Some(0))]);

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros(3, 2025))
        );
    }

    #[test]
    fn only_the_annual_payslip_of_the_year_before_does_not_stand_in_for_the_year() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_slips(&db, &[l16(2025, Some(3_300_000), Some(500_000))]);

        assert_eq!(
            year_page(&db).refund_estimate.unwrap().line,
            "Rough refund estimate: needs a payslip"
        );
    }

    #[test]
    fn werbungskosten_of_another_section_do_not_count_toward_the_excess() {
        let (_dir, db) = open_year_with(&rules());
        books_for(&db, 113_200);
        add_document(&db, "doc-gifts", |d| {
            d.item_key = Some("gifts".into());
            d.pay_date = Some("2026-04-04".into());
            d.paid_cents = Some(500_000);
        });
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));

        assert_eq!(
            year_page(&db).refund_estimate,
            Some(three_hundred_euros(3, 2026))
        );
    }

    #[test]
    fn a_year_with_only_other_sections_estimates_zero() {
        let (_dir, db) = open_year_with(&rules());
        add_document(&db, "doc-gifts", |d| {
            d.item_key = Some("gifts".into());
            d.pay_date = Some("2026-04-04".into());
            d.paid_cents = Some(500_000);
        });
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));

        assert_eq!(
            year_page(&db).refund_estimate.unwrap().line,
            "Rough refund estimate: €0.00"
        );
    }

    fn ruleset_of(rules: &Value) -> Ruleset {
        serde_json::from_value(rules.clone()).unwrap()
    }

    #[test]
    fn items_reported_by_others_never_count_as_claimed() {
        let rules = rules();
        let (_dir, db) = open_year_with(&rules);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));
        let claimed = [placed("books", 113_200), placed("employer", 500_000)];

        let result = refund(&db, 2026, &ruleset_of(&rules), &claimed, FORMAT).unwrap();

        assert_eq!(result, Some(three_hundred_euros(3, 2026)));
    }

    fn commuting_rules() -> Value {
        let mut rules = rules();
        rules["items"].as_array_mut().unwrap().extend([
            json!({
                "key": "commuting", "kz": "718", "name": "Commuting", "section": "werbungskosten",
                "kind": "documents", "counts": "besidesPauschale"
            }),
            json!({
                "key": "commuter-euro", "kz": "916", "name": "Commuter euro",
                "section": "werbungskosten", "kind": "documents", "counts": "taxCredit"
            }),
        ]);
        rules
    }

    #[test]
    fn the_refund_sorts_each_claimed_item_into_its_bucket_by_how_it_counts() {
        let rules = commuting_rules();
        let (_dir, db) = open_year_with(&rules);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));
        let claimed = [
            placed("books", 113_200),
            placed("commuting", 100_000),
            placed("commuter-euro", 20_000),
        ];

        let result = refund(&db, 2026, &ruleset_of(&rules), &claimed, FORMAT).unwrap();

        // Tax €1,757.40 falls to €1,169.80 on the income lowered by €1,000.00 above the Pauschale and €1,000.00
        // beside it, and to €969.80 after the €200.00 credit: €787.60 come back.
        assert_eq!(result.unwrap().line, "Rough refund estimate: about €780.00");
    }

    #[test]
    fn an_amount_beside_the_pauschale_estimates_like_the_same_amount_above_it() {
        let rules = commuting_rules();
        let (_dir, db) = open_year_with(&rules);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));

        let result = refund(
            &db,
            2026,
            &ruleset_of(&rules),
            &[placed("commuting", 100_000)],
            FORMAT,
        )
        .unwrap();

        assert_eq!(
            result,
            Some(RefundEstimate {
                line: "Rough refund estimate: about €300.00".into(),
                basis: "€1,000.00 beside the Pauschale, on about €23,800.00 taxable income (12 × the middle month of 3 payslips of 2026, without the 13th and 14th salary). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions."
                    .into(),
            })
        );
    }

    #[test]
    fn a_tax_credit_item_lowers_the_tax_by_its_amount() {
        let rules = commuting_rules();
        let (_dir, db) = open_year_with(&rules);
        add_slips(&db, &slips(2026, 3, 230_000, 30_000));

        let result = refund(
            &db,
            2026,
            &ruleset_of(&rules),
            &[placed("commuter-euro", 20_000)],
            FORMAT,
        )
        .unwrap();

        assert_eq!(
            result,
            Some(RefundEstimate {
                line: "Rough refund estimate: about €200.00".into(),
                basis: "€200.00 off the tax, on about €23,800.00 taxable income (12 × the middle month of 3 payslips of 2026, without the 13th and 14th salary). Rounded down; leaves out the Familienbonus, Sonderausgaben and other deductions."
                    .into(),
            })
        );
    }

    #[test]
    fn a_tax_credit_alone_in_a_year_without_a_payslip_asks_for_one() {
        let rules = commuting_rules();
        let (_dir, db) = open_year_with(&rules);

        let result = refund(
            &db,
            2026,
            &ruleset_of(&rules),
            &[placed("commuter-euro", 20_000)],
            FORMAT,
        )
        .unwrap();

        assert_eq!(
            result.unwrap().line,
            "Rough refund estimate: needs a payslip"
        );
    }

    #[test]
    fn an_owner_tariff_in_the_rules_wins_over_the_built_in_one() {
        let mut rules = rules();
        set(
            &mut rules,
            "/settings/werbungskostenpauschale",
            json!(100.0),
        );
        set(
            &mut rules,
            "/rates",
            json!({ "incomeTax": {
                "brackets": [
                    { "upTo": 1000.0, "percent": 0 },
                    { "upTo": 2000.0, "percent": 10 },
                    { "percent": 20 }
                ],
                "verkehrsabsetzbetrag": 50.0
            }}),
        );
        let (_dir, db) = open_year_with(&rules);
        add_slips(&db, &slips(2026, 3, 26_037, 1_000));

        let result = refund(
            &db,
            2026,
            &ruleset_of(&rules),
            &[placed("books", 120_300)],
            FORMAT,
        )
        .unwrap();

        assert_eq!(
            result,
            Some(RefundEstimate {
                line: "Rough refund estimate: about €200.00".into(),
                basis: basis("€1,103.00", "€100.00", "€2,900.00", 3, 2026),
            })
        );
    }

    #[test]
    fn a_year_without_a_tariff_in_its_rules_or_built_in_has_no_estimate() {
        let rules = minimal_rules(2027);
        let (_dir, db) = open_year_with(&rules);
        add_slips(&db, &slips(2027, 3, 230_000, 30_000));

        let result = refund(
            &db,
            2027,
            &ruleset_of(&rules),
            &[placed("books", 113_200)],
            FORMAT,
        )
        .unwrap();

        assert_eq!(result, None);
    }

    #[test]
    fn a_year_without_built_in_rules_estimates_with_the_tariff_of_its_own_rules() {
        let mut rules = minimal_rules(2027);
        set(
            &mut rules,
            "/rates",
            json!({ "incomeTax": {
                "brackets": [{ "percent": 20 }],
                "verkehrsabsetzbetrag": 0
            }}),
        );
        let (_dir, db) = open_year_with(&rules);

        let result = refund(&db, 2027, &ruleset_of(&rules), &[], FORMAT).unwrap();

        assert_eq!(result.unwrap().line, "Rough refund estimate: €0.00");
    }
}

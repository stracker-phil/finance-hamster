//! A typed Brutto, SV, LSt or net compared with the two payslips before it, to catch typos (ADR 0064): the same value as
//! one of them, a move in Brutto's direction, or a move that doesn't fit Brutto. The annual payslip (L16) is
//! compared with the sum of the twelve months instead (ADR 0066).

use serde::Serialize;
use ts_rs::TS;

use super::PayslipRow;
use super::edit::PayslipAmount;
use crate::date::month_name;
use crate::money::format_plain;
use crate::settings::NumberFormat;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum PayslipCheck {
    /// Equal to one of the two payslips before.
    Same,
    Up,
    Down,
    /// Moved while Brutto didn't (SV), or against Brutto: likely a typo.
    Odd,
}

/// The value a payslip is checked on: a net only as typed, since an empty one is Brutto − SV − LSt, whose marks
/// it would repeat.
fn amount(row: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Net => row.net,
        _ => earlier_amount(row, name),
    }
}

/// The value an earlier payslip is compared with; its net as typed or by default.
fn earlier_amount(row: &PayslipRow, name: PayslipAmount) -> Option<i64> {
    match name {
        PayslipAmount::Gross => row.gross,
        PayslipAmount::Social => row.social,
        PayslipAmount::Tax => row.tax,
        PayslipAmount::Net => row.net_or_default(),
        PayslipAmount::Payout => None,
    }
}

/// Same, Up or Down against the values before (newest first); None without any.
fn movement(value: i64, before: &[i64]) -> Option<PayslipCheck> {
    let last = *before.first()?;
    Some(if before.contains(&value) {
        PayslipCheck::Same
    } else if value > last {
        PayslipCheck::Up
    } else {
        PayslipCheck::Down
    })
}

/// The check of `name` on `row` and its tooltip; `earlier` are the payslips before it, newest first. January moves
/// on its own (new rates, caps and tax brackets), so it is never odd; LSt may move alone when an allowance changes,
/// so only a move against Brutto is odd for it, and for the net, which follows LSt.
pub fn check(
    row: &PayslipRow,
    earlier: &[PayslipRow],
    name: PayslipAmount,
    format: NumberFormat,
) -> Option<(PayslipCheck, String)> {
    let value = amount(row, name)?;
    let recent = &earlier[..earlier.len().min(2)];
    let before: Vec<(u32, i64)> = recent
        .iter()
        .filter_map(|p| Some((p.month, earlier_amount(p, name)?)))
        .collect();
    let values: Vec<i64> = before.iter().map(|(_, c)| *c).collect();
    let moved = movement(value, &values)?;
    let note = before
        .iter()
        .rev()
        .map(|(month, cents)| format!("{} {}", month_name(*month), format_plain(*cents, format)))
        .collect::<Vec<_>>()
        .join(" · ");
    if moved == PayslipCheck::Same || name == PayslipAmount::Gross || row.month == 1 {
        return Some((moved, note));
    }
    let gross_before: Vec<i64> = recent.iter().filter_map(|p| p.gross).collect();
    let Some(gross) = row.gross.and_then(|g| movement(g, &gross_before)) else {
        return Some((moved, note));
    };
    Some(match (gross, name) {
        (g, _) if g == moved => (moved, note),
        (PayslipCheck::Same, PayslipAmount::Net) => (
            moved,
            crate::tr!(
                "Brutto unchanged: LSt or an allowance changed? · {note}",
                "Brutto gleich: LSt oder ein Freibetrag geändert? · {note}"
            ),
        ),
        (PayslipCheck::Same, PayslipAmount::Tax) => (
            moved,
            crate::tr!(
                "Brutto unchanged: an allowance changed? · {note}",
                "Brutto gleich: ein Freibetrag geändert? · {note}"
            ),
        ),
        (PayslipCheck::Same, _) => (
            PayslipCheck::Odd,
            crate::tr!("Brutto unchanged · {note}", "Brutto gleich · {note}"),
        ),
        _ => (
            PayslipCheck::Odd,
            crate::tr!(
                "Brutto moved the other way · {note}",
                "Brutto in die andere Richtung · {note}"
            ),
        ),
    })
}

/// The annual payslip's `name` against the sum of the twelve monthly payslips: Same when equal, Odd when not;
/// None until every month has the value.
pub fn annual_check(
    annual: &PayslipRow,
    months: &[PayslipRow],
    name: PayslipAmount,
    format: NumberFormat,
) -> Option<(PayslipCheck, String)> {
    if matches!(name, PayslipAmount::Net | PayslipAmount::Payout) {
        return None;
    }
    let value = amount(annual, name)?;
    let values: Vec<i64> = months.iter().filter_map(|p| amount(p, name)).collect();
    if values.len() != 12 {
        return None;
    }
    let sum: i64 = values.iter().sum();
    let sum_text = format_plain(sum, format);
    Some(if sum == value {
        (
            PayslipCheck::Same,
            crate::tr!(
                "The 12 payslips add up to the same",
                "Die 12 Lohnzettel ergeben dasselbe"
            ),
        )
    } else {
        (
            PayslipCheck::Odd,
            crate::tr!(
                "The 12 payslips add up to {sum_text}",
                "Die 12 Lohnzettel ergeben {sum_text}"
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::PayslipCheck::{Down, Odd, Same, Up};
    use super::*;
    use crate::i18n::with_lang;
    use crate::settings::Language;

    const DOT: NumberFormat = NumberFormat::DotDecimal;

    /// A payslip with whole-euro Brutto, SV and LSt.
    fn slip(year: i32, month: u32, gross: i64, social: i64, tax: i64) -> PayslipRow {
        PayslipRow {
            id: format!("{year}-{month}"),
            year,
            month,
            file: None,
            file_hash: None,
            gross: Some(gross * 100),
            social: Some(social * 100),
            tax: Some(tax * 100),
            net: None,
            payout: None,
            home_office_days: None,
            note: String::new(),
            created_at: 0,
        }
    }

    fn mark(row: &PayslipRow, earlier: &[PayslipRow], name: PayslipAmount) -> Option<PayslipCheck> {
        check(row, earlier, name, DOT).map(|(mark, _)| mark)
    }

    fn marks(row: &PayslipRow, earlier: &[PayslipRow]) -> [Option<PayslipCheck>; 3] {
        [
            PayslipAmount::Gross,
            PayslipAmount::Social,
            PayslipAmount::Tax,
        ]
        .map(|n| mark(row, earlier, n))
    }

    /// January to February, newest first.
    fn jan_feb(gross: i64, social: i64, tax: i64) -> Vec<PayslipRow> {
        vec![
            slip(2026, 2, gross, social, tax),
            slip(2026, 1, gross, social, tax),
        ]
    }

    #[test]
    fn there_is_no_mark_for_an_empty_net_payout_an_empty_field_or_without_an_earlier_value() {
        let earlier = jan_feb(3450, 504, 400);
        let mut empty = slip(2026, 3, 3450, 504, 400);
        empty.social = None;
        let full = slip(2026, 3, 3450, 504, 400);
        let mut earlier_without_social = earlier.clone();
        for p in &mut earlier_without_social {
            p.social = None;
        }

        assert_eq!(mark(&full, &earlier, PayslipAmount::Net), None);
        assert_eq!(mark(&full, &earlier, PayslipAmount::Payout), None);
        assert_eq!(mark(&empty, &earlier, PayslipAmount::Social), None);
        assert_eq!(mark(&full, &[], PayslipAmount::Gross), None);
        assert_eq!(
            mark(&full, &earlier_without_social, PayslipAmount::Social),
            None
        );
    }

    #[test]
    fn a_value_equal_to_either_of_the_two_before_is_the_same() {
        let earlier = vec![slip(2026, 2, 3450, 504, 400), slip(2026, 1, 3000, 450, 300)];

        for (gross, expected) in [
            (3450, Same),
            (3000, Same),
            (3600, Up),
            (3100, Down),
            (2900, Down),
        ] {
            let row = slip(2026, 3, gross, 504, 400);

            assert_eq!(
                mark(&row, &earlier, PayslipAmount::Gross),
                Some(expected),
                "{gross}"
            );
        }
    }

    #[test]
    fn only_the_two_most_recent_payslips_are_compared() {
        let earlier = vec![
            slip(2026, 3, 3450, 504, 400),
            slip(2026, 2, 3450, 504, 400),
            slip(2026, 1, 3000, 450, 300),
        ];
        let row = slip(2026, 4, 3000, 450, 300);

        assert_eq!(mark(&row, &earlier, PayslipAmount::Gross), Some(Down));
    }

    #[test]
    fn brutto_is_up_or_down_against_the_newest_earlier_value() {
        let earlier = vec![slip(2026, 2, 3450, 504, 400), slip(2026, 1, 3800, 504, 400)];

        assert_eq!(
            mark(
                &slip(2026, 3, 3500, 504, 400),
                &earlier,
                PayslipAmount::Gross
            ),
            Some(Up)
        );
        assert_eq!(
            mark(
                &slip(2026, 3, 3300, 504, 400),
                &earlier,
                PayslipAmount::Gross
            ),
            Some(Down)
        );
    }

    #[test]
    fn social_insurance_unchanged_at_the_ceiling_while_brutto_rises_is_the_same() {
        let earlier = jan_feb(3450, 540, 400);
        let row = slip(2026, 3, 3700, 540, 450);

        assert_eq!(marks(&row, &earlier), [Some(Up), Some(Same), Some(Up)]);
    }

    #[test]
    fn the_month_after_a_thirteenth_salary_equals_the_month_before_it() {
        let earlier = vec![
            slip(2026, 5, 6900, 1000, 900),
            slip(2026, 4, 3450, 504, 400),
        ];
        let row = slip(2026, 6, 3450, 504, 400);

        assert_eq!(marks(&row, &earlier), [Some(Same), Some(Same), Some(Same)]);
    }

    #[test]
    fn a_thirteenth_salary_month_is_up_in_all_three() {
        let earlier = jan_feb(3450, 504, 400);
        let row = slip(2026, 3, 6900, 1000, 900);

        assert_eq!(marks(&row, &earlier), [Some(Up), Some(Up), Some(Up)]);
    }

    #[test]
    fn a_month_with_unpaid_leave_is_down_in_all_three() {
        let earlier = jan_feb(3450, 504, 400);
        let row = slip(2026, 3, 2500, 450, 300);

        assert_eq!(marks(&row, &earlier), [Some(Down), Some(Down), Some(Down)]);
    }

    #[test]
    fn social_insurance_moving_while_brutto_stays_is_odd_and_the_note_lists_the_months_oldest_first()
     {
        let earlier = jan_feb(3450, 504, 400);
        let row = slip(2026, 3, 3450, 540, 400);

        assert_eq!(
            check(&row, &earlier, PayslipAmount::Social, DOT),
            Some((
                Odd,
                "Brutto unchanged · January 504.00 · February 504.00".to_string()
            ))
        );
        assert_eq!(
            check(
                &slip(2026, 3, 3450, 480, 400),
                &earlier,
                PayslipAmount::Social,
                DOT
            )
            .map(|(mark, _)| mark),
            Some(Odd)
        );
    }

    #[test]
    fn social_insurance_or_tax_moving_against_brutto_is_odd() {
        let earlier = jan_feb(3450, 504, 400);

        for (name, row) in [
            (PayslipAmount::Social, slip(2026, 3, 3600, 450, 400)),
            (PayslipAmount::Tax, slip(2026, 3, 3600, 504, 350)),
            (PayslipAmount::Social, slip(2026, 3, 3300, 540, 400)),
            (PayslipAmount::Tax, slip(2026, 3, 3300, 504, 450)),
        ] {
            let field = match name {
                PayslipAmount::Social => "504.00",
                _ => "400.00",
            };
            let expected =
                format!("Brutto moved the other way · January {field} · February {field}");

            assert_eq!(
                check(&row, &earlier, name, DOT),
                Some((Odd, expected)),
                "{name:?} {row:?}"
            );
        }
    }

    #[test]
    fn tax_moving_while_brutto_stays_is_up_or_down_with_an_allowance_note() {
        let earlier = jan_feb(3450, 504, 400);

        for (tax, expected) in [(450, Up), (350, Down)] {
            let row = slip(2026, 3, 3450, 504, tax);

            assert_eq!(
                check(&row, &earlier, PayslipAmount::Tax, DOT),
                Some((
                    expected,
                    "Brutto unchanged: an allowance changed? · January 400.00 · February 400.00"
                        .to_string()
                )),
                "{tax}"
            );
        }
    }

    #[test]
    fn january_is_never_odd_because_rates_and_brackets_move_on_their_own() {
        let december = vec![
            slip(2025, 12, 3450, 504, 400),
            slip(2025, 11, 3450, 504, 400),
        ];

        for (row, expected) in [
            (
                slip(2026, 1, 3450, 540, 450),
                [Some(Same), Some(Up), Some(Up)],
            ),
            (
                slip(2026, 1, 3600, 450, 350),
                [Some(Up), Some(Down), Some(Down)],
            ),
        ] {
            assert_eq!(marks(&row, &december), expected, "{row:?}");
        }
        assert_eq!(
            check(
                &slip(2026, 1, 3450, 540, 400),
                &december,
                PayslipAmount::Social,
                DOT
            ),
            Some((Up, "November 504.00 · December 504.00".to_string()))
        );
    }

    #[test]
    fn without_brutto_on_the_row_or_before_social_insurance_and_tax_show_their_own_move() {
        let earlier = jan_feb(3450, 504, 400);
        let mut no_gross = slip(2026, 3, 0, 540, 350);
        no_gross.gross = None;
        let mut earlier_no_gross = earlier.clone();
        for p in &mut earlier_no_gross {
            p.gross = None;
        }

        assert_eq!(marks(&no_gross, &earlier), [None, Some(Up), Some(Down)]);
        assert_eq!(
            marks(&slip(2026, 3, 3450, 540, 350), &earlier_no_gross),
            [None, Some(Up), Some(Down)]
        );
        assert_eq!(
            check(&no_gross, &earlier, PayslipAmount::Social, DOT),
            Some((Up, "January 504.00 · February 504.00".to_string()))
        );
    }

    fn with_net(mut row: PayslipRow, euros: i64) -> PayslipRow {
        row.net = Some(euros * 100);
        row
    }

    fn net_check(row: &PayslipRow, earlier: &[PayslipRow]) -> Option<(PayslipCheck, String)> {
        check(row, earlier, PayslipAmount::Net, DOT)
    }

    const NET_NOTE: &str = "January 2,546.00 · February 2,546.00";

    #[test]
    fn a_typed_net_equal_to_one_of_the_two_before_is_the_same() {
        let earlier = vec![
            with_net(slip(2026, 2, 3450, 504, 400), 2500),
            slip(2026, 1, 3450, 504, 400),
        ];

        for (net, expected_note) in [
            (2500, "January 2,546.00 · February 2,500.00"),
            (2546, "January 2,546.00 · February 2,500.00"),
        ] {
            let row = with_net(slip(2026, 3, 3600, 504, 400), net);

            assert_eq!(
                net_check(&row, &earlier),
                Some((Same, expected_note.to_string())),
                "{net}"
            );
        }
    }

    #[test]
    fn a_typed_net_follows_brutto_or_is_odd_against_it() {
        let earlier = jan_feb(3450, 504, 400);
        let other_way = format!("Brutto moved the other way · {NET_NOTE}");

        for (gross, net, expected) in [
            (3600, 2700, (Up, NET_NOTE.to_string())),
            (3600, 2400, (Odd, other_way.clone())),
            (3300, 2400, (Down, NET_NOTE.to_string())),
            (3300, 2700, (Odd, other_way.clone())),
        ] {
            let row = with_net(slip(2026, 3, gross, 504, 400), net);

            assert_eq!(net_check(&row, &earlier), Some(expected), "{gross} {net}");
        }
    }

    #[test]
    fn a_typed_net_moving_while_brutto_stays_keeps_up_or_down_with_an_lst_note() {
        let earlier = jan_feb(3450, 504, 400);

        for (net, expected) in [(2600, Up), (2500, Down)] {
            let row = with_net(slip(2026, 3, 3450, 504, 400), net);

            assert_eq!(
                net_check(&row, &earlier),
                Some((
                    expected,
                    format!("Brutto unchanged: LSt or an allowance changed? · {NET_NOTE}")
                )),
                "{net}"
            );
        }
    }

    #[test]
    fn a_typed_net_in_january_is_never_odd() {
        let december = vec![
            slip(2025, 12, 3450, 504, 400),
            slip(2025, 11, 3450, 504, 400),
        ];

        for (gross, net, expected) in [(3600, 2400, Down), (3300, 2700, Up), (3450, 2546, Same)] {
            let row = with_net(slip(2026, 1, gross, 504, 400), net);

            assert_eq!(
                net_check(&row, &december).map(|(mark, _)| mark),
                Some(expected),
                "{gross} {net}"
            );
        }
    }

    #[test]
    fn a_typed_net_without_brutto_shows_its_own_move() {
        let earlier = jan_feb(3450, 504, 400);
        let mut row = with_net(slip(2026, 3, 0, 504, 400), 2700);
        row.gross = None;

        assert_eq!(net_check(&row, &earlier), Some((Up, NET_NOTE.to_string())));
    }

    #[test]
    fn the_net_notes_read_in_german() {
        let earlier = jan_feb(3450, 504, 400);

        let notes: Vec<String> = with_lang(Language::De, || {
            [(3450, 2600), (3600, 2400)]
                .into_iter()
                .map(|(gross, net)| {
                    net_check(&with_net(slip(2026, 3, gross, 504, 400), net), &earlier)
                        .unwrap()
                        .1
                })
                .collect()
        });

        assert_eq!(
            notes,
            [
                "Brutto gleich: LSt oder ein Freibetrag geändert? · Januar 2,546.00 · Februar 2,546.00",
                "Brutto in die andere Richtung · Januar 2,546.00 · Februar 2,546.00",
            ]
        );
    }

    #[test]
    fn the_note_of_a_single_earlier_value_names_just_that_month() {
        let earlier = vec![slip(2026, 2, 3450, 504, 400)];

        assert_eq!(
            check(
                &slip(2026, 3, 3500, 504, 400),
                &earlier,
                PayslipAmount::Gross,
                DOT
            ),
            Some((Up, "February 3,450.00".to_string()))
        );
    }

    #[test]
    fn the_note_follows_the_number_format() {
        let earlier = jan_feb(3450, 504, 400);

        let (_, note) = check(
            &slip(2026, 3, 3500, 504, 400),
            &earlier,
            PayslipAmount::Gross,
            NumberFormat::CommaDecimal,
        )
        .unwrap();

        assert_eq!(note, "January 3.450,00 · February 3.450,00");
    }

    #[test]
    fn the_notes_read_in_german() {
        let earlier = jan_feb(3450, 504, 400);

        let notes: Vec<String> = with_lang(Language::De, || {
            [
                (PayslipAmount::Social, slip(2026, 3, 3450, 540, 400)),
                (PayslipAmount::Tax, slip(2026, 3, 3450, 504, 450)),
                (PayslipAmount::Social, slip(2026, 3, 3600, 450, 400)),
                (PayslipAmount::Gross, slip(2026, 3, 3600, 504, 400)),
            ]
            .into_iter()
            .map(|(name, row)| check(&row, &earlier, name, DOT).unwrap().1)
            .collect()
        });

        assert_eq!(
            notes,
            [
                "Brutto gleich · Januar 504.00 · Februar 504.00",
                "Brutto gleich: ein Freibetrag geändert? · Januar 400.00 · Februar 400.00",
                "Brutto in die andere Richtung · Januar 504.00 · Februar 504.00",
                "Januar 3,450.00 · Februar 3,450.00",
            ]
        );
    }

    #[test]
    fn the_marks_travel_with_camel_case_names() {
        let names: Vec<serde_json::Value> = [Same, Up, Down, Odd]
            .iter()
            .map(|m| serde_json::to_value(m).unwrap())
            .collect();

        assert_eq!(
            names,
            [
                serde_json::json!("same"),
                serde_json::json!("up"),
                serde_json::json!("down"),
                serde_json::json!("odd")
            ]
        );
    }

    fn twelve_months(gross: i64, social: i64, tax: i64) -> Vec<PayslipRow> {
        (1..=12)
            .map(|m| slip(2025, m, gross, social, tax))
            .collect()
    }

    fn annual_mark(
        annual: &PayslipRow,
        months: &[PayslipRow],
        name: PayslipAmount,
    ) -> Option<(PayslipCheck, String)> {
        annual_check(annual, months, name, DOT)
    }

    #[test]
    fn an_annual_payslip_equal_to_the_sum_of_twelve_months_is_the_same() {
        let months = twelve_months(3000, 500, 400);
        let annual = slip(2025, 13, 36_000, 6_000, 4_800);

        for name in [
            PayslipAmount::Gross,
            PayslipAmount::Social,
            PayslipAmount::Tax,
        ] {
            assert_eq!(
                annual_mark(&annual, &months, name),
                Some((Same, "The 12 payslips add up to the same".to_string())),
                "{name:?}"
            );
        }
    }

    #[test]
    fn an_annual_payslip_that_differs_from_the_sum_is_odd_and_names_the_sum() {
        let months = twelve_months(3000, 500, 400);
        let annual = slip(2025, 13, 36_100, 6_000, 4_700);

        assert_eq!(
            annual_mark(&annual, &months, PayslipAmount::Gross),
            Some((Odd, "The 12 payslips add up to 36,000.00".to_string()))
        );
        assert_eq!(
            annual_mark(&annual, &months, PayslipAmount::Social).map(|(m, _)| m),
            Some(Same)
        );
        assert_eq!(
            annual_mark(&annual, &months, PayslipAmount::Tax),
            Some((Odd, "The 12 payslips add up to 4,800.00".to_string()))
        );
    }

    #[test]
    fn the_annual_check_follows_the_number_format_and_the_language() {
        let months = twelve_months(3000, 500, 400);
        let annual = slip(2025, 13, 36_100, 6_000, 4_800);

        assert_eq!(
            annual_check(
                &annual,
                &months,
                PayslipAmount::Gross,
                NumberFormat::CommaDecimal
            ),
            Some((Odd, "The 12 payslips add up to 36.000,00".to_string()))
        );
        let german = with_lang(Language::De, || {
            [PayslipAmount::Gross, PayslipAmount::Social]
                .map(|name| annual_mark(&annual, &months, name).unwrap().1)
        });
        assert_eq!(
            german,
            [
                "Die 12 Lohnzettel ergeben 36,000.00",
                "Die 12 Lohnzettel ergeben dasselbe"
            ]
        );
    }

    #[test]
    fn there_is_no_annual_mark_before_all_twelve_months_have_the_value() {
        let annual = slip(2025, 13, 36_000, 6_000, 4_800);
        let mut months = twelve_months(3000, 500, 400);
        months.pop();
        let mut one_without_social = twelve_months(3000, 500, 400);
        one_without_social[4].social = None;

        assert_eq!(annual_mark(&annual, &months, PayslipAmount::Gross), None);
        assert_eq!(annual_mark(&annual, &[], PayslipAmount::Gross), None);
        assert_eq!(
            annual_mark(&annual, &one_without_social, PayslipAmount::Social),
            None
        );
        assert_eq!(
            annual_mark(&annual, &one_without_social, PayslipAmount::Gross).map(|(m, _)| m),
            Some(Same)
        );
    }

    #[test]
    fn there_is_no_annual_mark_for_an_empty_field_net_or_payout() {
        let months = twelve_months(3000, 500, 400);
        let mut annual = slip(2025, 13, 36_000, 6_000, 4_800);
        annual.social = None;
        let months_with_net: Vec<PayslipRow> =
            months.iter().cloned().map(|p| with_net(p, 2100)).collect();

        assert_eq!(annual_mark(&annual, &months, PayslipAmount::Social), None);
        assert_eq!(
            annual_mark(
                &with_net(annual.clone(), 25_200),
                &months_with_net,
                PayslipAmount::Net
            ),
            None
        );
        assert_eq!(annual_mark(&annual, &months, PayslipAmount::Net), None);
        assert_eq!(annual_mark(&annual, &months, PayslipAmount::Payout), None);
    }
}

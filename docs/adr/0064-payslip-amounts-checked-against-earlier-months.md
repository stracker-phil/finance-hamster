# 0064. Payslip amounts checked against the months before

## Status

Accepted (2026-11-18). Hamster's own.

## Context

Brutto, SV and LSt are typed from the paper every month, and a slipped digit (540 for 504) goes unnoticed. The
three move together: SV follows Brutto mechanically up to the contribution ceiling, LSt follows it too but also moves
when a tax allowance (Familienbonus, Pendlerpauschale) starts or ends.

## Decision

Rust compares each typed Brutto, SV and LSt with the two payslips before it, across the year boundary
(`payslips/check.rs`), and the form shows one mark beside the field, with the earlier values as its tooltip:

- **✓** the value equals one of the two before (a month after a 13th/14th salary or a one-off payment equals the
  month before it; SV at the ceiling stays equal when Brutto rises).
- **↑ / ↓** Brutto moved; SV and LSt moved in Brutto's direction.
- **⚠** SV moved while Brutto stayed, or SV or LSt moved against Brutto.
- LSt moving while Brutto stayed is ↑/↓ with the note "an allowance changed?", not ⚠.
- January is never ⚠: new rates, caps and tax brackets move SV and LSt on their own.
- No mark for an empty field, net, payout, or without an earlier value.

- Rejected: ✓ for equal and ↑ for higher only, unlinked: a higher typo looks like a raise.
- Rejected: comparing SV's share of Brutto: more noise around the ceiling and the reduced unemployment rates.

## Consequences

- A typo in a month where Brutto also moved the same way isn't caught; the tooltip still shows the earlier values.
- Rare legitimate SV changes without a Brutto change (age-related contribution changes) show ⚠.

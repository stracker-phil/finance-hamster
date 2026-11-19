# 0069. A typed net is checked like the income tax

## Status

Accepted (2026-11-19). Hamster's own. Extends the month-to-month check of 0064.

## Context

0064 checks Brutto, SV and LSt against the two payslips before. A net left empty is Brutto − SV − LSt, so a mark
on it would only repeat theirs. A net typed from the payslip is a fourth number that can be mistyped.

## Decision

- Only a typed net is checked, against the two payslips before (their net as typed or by default).
- It follows the LSt rule: the same value or a move in Brutto's direction is fine; with Brutto unchanged a move is
  shown as up or down with the hint "LSt or an allowance changed?"; a move against Brutto is odd.
- January moves on its own and is never odd, as in 0064. The annual payslip has no net (0067).

## Consequences

- An empty net never carries a mark.

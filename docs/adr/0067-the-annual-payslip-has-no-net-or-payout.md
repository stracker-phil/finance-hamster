# 0067. The annual payslip (L16) has no net or payout

## Status

Accepted (2026-11-19). Hamster's own. Supersedes the "same fields" of 0066.

## Context

0066 gave the L16 the same form as a month, with net and payout falling back to their defaults. The L16 prints
neither: only the gross and what was withheld from it. Fields for values the paper doesn't have invite typing
numbers from elsewhere, and the Payslips list showed a payout for it that no bank line carries.

## Decision

- The L16's form has Brutto, SV and LSt, the home office days and the note; no net and no payout. Its heading
  is "This year" where a month's is "This month".
- The tax year's sidebar takes the L16's net as Brutto − SV − LSt once all three are typed, else the months' sum.
- The Payslips list shows no payout on the L16's row.
- A net or payout stored on a month moved to the L16 stays in the row, unused, and comes back if it moves back.

## Consequences

- The L16's form is shorter than a month's; the field order is the same.

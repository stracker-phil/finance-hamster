# 0067. The annual payslip (L16) gives the year's values; it has no net or payout

## Status

Accepted (2026-11-19). Hamster's own.
Changed 2026-11-19: the L16's form has no net or payout; 0066 gave it the same fields as a month.

## Context

After the year ends, the employer issues the Lohnzettel L16: the year's Bruttobezüge, the SV and income tax
withheld, and the Telearbeitstage. It is what the tax office itself receives. The monthly payslips stay useful
during the year (a typo shows in the month it is made), but they only approximate the year: a month can be
missing or mistyped, and the home office days answer only once all twelve have them (ADR 0063). The L16 prints
no net and no payout.

## Decision

- **The L16 is the year's month 13** in the `payslips` table: same form layout, PDF handling, stepping and lock
  as a month. Its PDF is `docs/<year>/payslips/<year>-L16.pdf`. Dokumente → Lohnzettel lists it after December
  once it exists or the year is over; the month picker offers it as "Annual payslip (L16)". A dropped PDF whose
  top names "L16" is guessed as the L16 of the year its period ends in.
- **Its form has Brutto, SV and LSt, the home office days and the note**; no net and no payout. Brutto is
  "Bruttobezüge" (210), SV and LSt are the totals withheld. Its heading is "This year" where a month's is "This
  month". The Payslips list shows no payout on its row. A net or payout stored on a month moved to the L16
  stays in the row, unused, and comes back if it moves back.
- **When present, it overrides:**
  - The tax year's sidebar shows its values instead of the months' sums, each with ✓ when the twelve months add
    up to the same and ⚠ with their sum when not (no mark before all twelve have the value). Its net is Brutto −
    SV − LSt once all three are typed, else the months' sum.
  - Its Telearbeitstage answer the home office question, over a typed answer and the months; the field is
    read-only and says the L16 gives it. Removing the L16 brings back the typed answer or the months.
  - The refund estimate (ADR 0065) takes 12/14 of its Brutto minus SV as the income.
  - The month-to-month check (ADR 0064) never compares with it.
- **Absent:** everything works from the months.
- **Today** shows one step per open year with payslips: the months already paid that are missing, and once the
  year is over, the missing L16 (which makes the months unnecessary).

- Rejected: the L16 as a document of its own kind: it has no vendor, item or ANV amount (as in ADR 0055).
- Rejected: a separate table: every reader of payslips would need a second query for the same fields.
- Rejected: typing all of the L16's boxes: only these fields feed anything in Hamster.
- Rejected: the same fields as a month, with net and payout falling back to their defaults (0066): fields for
  values the paper doesn't have invite numbers from elsewhere, and the list showed a payout no bank line carries.

## Consequences

- Readers of the `payslips` table that mean the months skip month 13 (`payslips::monthly`).
- The estimate's 12/14 assumes the 13th and 14th salary equal a month; tax-free parts on the L16 make it
  slightly high, which the rounding down mostly absorbs.

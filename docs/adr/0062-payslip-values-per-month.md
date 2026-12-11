# 0062. Every payslip value is the month's own

## Status

Accepted (2026-11-18). Hamster's own. Replaces the home office clause of ADR 0055.
Changed 2026-11-18: how the days answer the year's question is ADR 0063.

## Context

ADR 0055 stored the home office days as the year so far, from the payslip's annual sums, while every other
value on the form is the month's own; the payslip also lists the month's own days among its pay lines. The owner found the mix confusing: in February the form asked for January's
and February's days together, next to amounts that hold February only. The form also carried the employer's
Homeoffice-Pauschale, which the owner isn't paid; it read as a second home office field.

## Decision

- **Home office days are the month's own** (column `home_office_days`). The year's days are the sum of its
  payslips; when that sum answers the `telearbeitstage` question is ADR 0063. Under the field the form shows
  the year so far, to compare with the payslip's annual sum.
- **Migration 20** fills the new column from the old year-to-date counts: each month's count minus the latest
  earlier month's count of the same year, never below 0. The old `telework_days` column stays for the
  journal's older ops.
- **No employer allowance field.** The column `home_office_pay` stays for the journal; nothing reads it.
- **Social insurance and income tax are sums:** the running line (`lfd`) plus the special payment's line (`SZ`)
  of the 13th and 14th salaries. Gross includes the special payment, so gross minus both sums is the printed net.
- **Net and payout have defaults:** left empty, net stands for gross minus social insurance and income tax, and
  payout for net. The form shows the default as the field's placeholder; the list and the year's sums use it.

- Rejected: the latest payslip's year-to-date count as the month's value (ADR 0055, 2026-11-15): it mixed the
  year so far with values that hold one month.
- Rejected: the months' sum answering the question as soon as one month had days (2026-11-18): a partial year
  looked answered (ADR 0063).

## Consequences

- A month typed with the year-to-date count by habit would count twice; the hint under the field names the
  year so far, so the difference shows.
- Deductions after net (a benefit in kind, an advance) make the payout differ from net; the printed payout is
  then typed over the default.

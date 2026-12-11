# 0055. Payslips are their own record

## Status

Accepted (2026-11-15). Hamster's own.
Changed 2026-11-15: payslips are listed and edited in Dokumente, and the tax year's sidebar shows their sums (ADR
0056).
Changed 2026-11-18: home office days are each month's own (ADR 0062), and how they answer the year's question
is ADR 0063; they were the latest payslip's year-to-date count.

## Context

The bank statement shows only the salary's payout. The payslip carries what the tax year needs or what the
owner wants to see: gross, social insurance, income tax, the employer's tax-free home office allowance, and
the home office days (Telearbeitstage). The owner typed the home office days into the tax year by hand.

## Decision

- **A record of its own** (`payslips/`, table `payslips`), not a kind of document. A payslip has no vendor,
  item, work share or depreciation, and folding it into `documents/` would add a condition to each of those.
  One payslip per year and month. Every value is optional, so it can be typed without its PDF and filled bit
  by bit. Each change is one undoable op. A closed year freezes its payslips (`db/frozen.rs`).
- **The PDF** is copied to `docs/<year>/payslips/<yyyy-mm>.pdf`, from the payslip's page or from the sheet
  for a dropped PDF, which offers Invoice, Payslip or Other and guesses the month from a "<month> <year>" at the
  top.
- **The payslips' home office days** feed the year's `telearbeitstage` question (ADR 0062, ADR 0063).
- **Where payslips show** is ADR 0056: Dokumente → Payslips lists and edits them; the tax year's sidebar shows
  the year's sums.
- Union dues aren't a payslip field. The owner pays them privately; if an employer withholds them, they
  are already counted in payroll and must not be entered in KZ 717 again.

- Rejected: payslips as documents with a kind column, because of the conditions above.
- Rejected: a panel beside the tax year page that listed and edited the months (2026-11-15): Dokumente holds
  every PDF (ADR 0056).
- Rejected: the latest payslip's year-to-date days as the year's answer (2026-11-15): every other value on the
  form is the month's own (ADR 0062).

## Consequences

- Nothing here changes a copy value. Payslips only answer a question and give the owner the year's overview.
- Reading the numbers from the PDF (a parser for the payroll layout), linking the payout to the salary line,
  and using the employer's allowance in the KZ 169 note are possible next steps.

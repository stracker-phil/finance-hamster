# 0065. A rough refund estimate, leaning low

## Status

Accepted (2026-11-19). Hamster's own. An exception to "no tax calculation" in the scope, approved by the owner.

## Context

Hamster collects Werbungskosten and ends each year in Kennzahl totals; it never calculates tax. The owner still
wants to know roughly what the effort brings back before filing. The payslips give Brutto and SV for each month,
and the Werbungskosten are on the tax year page. Exact results would need the annual payslip (L16), the split of
the 13th and 14th salary (taxed apart at a flat rate) and every other deduction, which Hamster doesn't have.

## Decision

The tax year page shows one line under its total: "Rough refund estimate: about €520", with what it rests on as
its tooltip (`year/estimate.rs`). It is the income tax on the year's taxable income minus the tax on that income
less the Werbungskosten above the Pauschale, each after the Verkehrsabsetzbetrag and never below 0:

- **Werbungskosten:** the amounts of the Werbungskosten section, without items others report (payroll already
  counts those), minus the Werbungskostenpauschale, which payroll already applies.
- **Taxable income:** 12 × the lower middle month of Brutto minus SV over the year's payslips (else the year
  before's), minus the Pauschale. The middle month ignores the 13th and 14th salary; 12 instead of 14 leaves them
  out.
- **Tariff:** `rates.incomeTax` in the rules file (brackets and Verkehrsabsetzbetrag, with source and `verified`).
  An owner's version without it uses the built-in tariff of that year; a draft for the next year drops it, since
  the brackets are indexed every year. Without any tariff the line is hidden.
- **Leaning low:** wherever a guess is needed, the lower refund wins: the lower middle month, the Pauschale
  subtracted from all Werbungskosten, no extra deductions, the result rounded down to €10.
- Without Werbungskosten above the Pauschale the line says €0; without a payslip it asks for one.
- The estimate never changes a copy value, a Kennzahl or a note, and is never written anywhere.

- Rejected: an exact assessment from the L16: it needs every deduction and the flat-rate tax of the 13th and 14th
  salary, which is the tax calculation Hamster stays out of.
- Rejected: the marginal rate times the excess: wrong across a bracket border and below the tax-free amount.

## Consequences

- The real refund is usually higher: the Familienbonus, Sonderausgaben, a fluctuating income and the
  Pendlerpauschale aren't in it. It can be lower when the Familienbonus already brings the tax to 0.
- Each year's rules file needs the tariff; the checks refuse brackets out of order.

# 0114. The FinanzOnline view follows the L1 form

## Status

Accepted (2026-12-04). Hamster's own. Replaces the number order of ADR 0052's FinanzOnline view; refines ADR 0099
(the report's cover).

## Context

The FinanzOnline view and the report's cover listed the Kennzahlen by number. FinanzOnline asks for them in
another order, spread over tabs and headings: on the Werbungskosten tab, KZ 718 comes first, KZ 274 before
KZ 169 and KZ 724 last. Filing meant searching the list for the next field.

## Decision

- **A table of the form** (`year/form.rs`, described in `docs/finanzonline.md`) gives each known Kennzahl its
  tab, with the tab's number in the form, its heading and its place under it. It is code, not rules data: it
  describes FinanzOnline's screens, holds for every year and also places items in older or owner-changed rules.
- **The FinanzOnline view** shows each tab that has a Kennzahl as a heading ("Tab 3 · Pendlerpauschale/-euro,
  Werbungskosten"), the form's headings under it, then the Kennzahlen in the form's order. Two headings carry
  a line on what the form asks there that Hamster doesn't track (Telearbeitspauschale, the occupation).
- **Kennzahlen the table doesn't know** follow in a last group, "Other Kennzahlen", by number.
- **The report's cover** lists the Kennzahlen in the same order, with the tab and heading as lines between
  them; the receipt numbers follow that order.
- Tab and heading names stay FinanzOnline's German in both languages (ADR 0052).

- Rejected: the Kennzahlen in number order (ADR 0052, 2026-11-15): filing meant searching the list for the next
  field.

## Consequences

- Filing reads the view top to bottom, field by field, as the form asks.
- A change to the form needs the table and `docs/finanzonline.md` updated; the rules files stay as they are.

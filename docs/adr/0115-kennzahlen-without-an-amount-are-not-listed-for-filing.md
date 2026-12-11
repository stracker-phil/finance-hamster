# 0115. Kennzahlen without an amount are not listed for filing

## Status

Accepted (2026-12-04). Hamster's own. Applies to the FinanzOnline view (ADR 0052), the report's cover (ADR 0099)
and the form order (ADR 0114).

## Context

The FinanzOnline view and the report's cover listed every Kennzahl of the rules, `0,00` where nothing counts.
FinanzOnline's fields left empty are not sent, so the owner skips those fields; the zero lines only made the
list longer to read.

## Decision

- A Kennzahl is listed for filing (`YearPage.filing`, and with it the report) only when its copy value isn't
  zero. A closed year judges by the filed values it restores.
- A Kennzahl others report never counts, so it isn't listed either.
- With nothing to enter, the FinanzOnline view says so in one line; the report's cover shows only the sum.
- The Categories view still lists every category, empty ones too (ADR 0052, ADR 0053).

- Rejected: every Kennzahl with `0,00` where nothing counts, like the form (0053, 2026-11-15): the owner skips
  those fields anyway.

## Consequences

- The FinanzOnline view and the report's cover hold exactly the fields to fill in.
- A Kennzahl whose only rows are drafts without an amount drops out until they count; Needs attention still
  lists those drafts.

# 0091. The tax year export bundles chosen receipts and other documents, each once

## Status

Accepted (2026-11-20). Hamster's own. Builds on the report of ADR 0099.
Changed 2026-11-24: the export picks receipts and other documents separately; 0086 offered the report alone or
with every PDF.
Changed 2026-11-28: the "Anhang" index gave way to the Einzelaufstellung's Seite column (ADR 0099).

## Context

For an appointment at the tax office the owner needs the report and the evidence behind it in one stack: the
receipts, the annual payslip (L16) and letters that don't count as Werbungskosten but belong to the return, such
as a social insurance demand. The tax office often asks only for the documents that explain one fact, without
the invoices behind the Kennzahlen, or the other way round.

## Decision

- The export sheet lists checkboxes: Summary (always on, can't be turned off), Documents (the receipts behind the
  Kennzahlen and the year's L16), Other Documents (those set for the year in their "Tax export" field, listed
  only when the year has some) and Notes (ADR 0100). The groups are off by default; with none, the export is
  the report alone.
- `report::bundle::BundleParts` names the chosen groups, and the bundle appends only those after the report:
  - every receipt once, in the order of its number (B1, B2, …); a standing invoice paid twelve times is one
    receipt;
  - the year's L16, when its PDF is kept;
  - each other document set for the year (A1, A2, …), by date (ADR 0089).
- Each page of an appended document carries its stamp (`B3 · KZ 720`, `L16 2025`, `A1 · Anlage`; ADR 0098, ADR
  0101) and the page mark (ADR 0110); the original content stays as it is.
- A PDF that is gone or unreadable gets a page saying so instead of failing the export; the sheet says how many
  are missing before exporting.
- The owner's name, tax number and SV-Nummer are set in Settings → Tax Rules, empty by default, and appear on
  exports only; the snapshot written on closing leaves them off.

- Rejected: two modes, Summary or Summary and Documents (0086, 2026-11-20): the tax office often wants only one
  group.
- Rejected: an "Anhang" index with each document's first page (0086): ADR 0099's table lists the same pages.

## Consequences

- One file holds everything for the appointment, and a printout can be matched row by row to its receipts.
- The numbering of receipts (B) and other documents (A) stays the same whichever groups are chosen.
- The bundle can grow large with many scans; it is written only when asked for and never kept by Hamster.

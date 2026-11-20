# 0086. The tax year bundle holds every receipt once

## Status

Accepted (2026-11-20). Hamster's own. Extends 0085.

## Context

For an appointment at the tax office the owner needs the report and the evidence behind it in one stack: the
receipts, the annual payslip (L16) and letters that don't count as Werbungskosten but belong to the return,
such as a social insurance demand. Bringing a second, hand-made stack defeats the point of the report.

## Decision

- Export Tax Year offers two modes in a sheet: Summary (the report of ADR 0085) and Summary and Documents.
- Summary and Documents appends, after an "Anhang" index with each document's first page:
  - every receipt once, in the order of its number (B1, B2, …); a standing invoice paid twelve times is one
    receipt;
  - the year's L16, when its PDF is kept;
  - each other document the owner set for the year in its "Tax export" field (A1, A2, …).
- Each appended document's first page gets a small label (`B3 · KZ 720`, `L16 2025`, `A1 · Anlage`) as a PDF
  annotation; the original pages stay as they are.
- A PDF that is gone or unreadable gets a page saying so instead of failing the export; the sheet says how
  many are missing before exporting.
- The owner's name and tax number, set in Settings → Tax Rules and empty by default, appear on the cover of
  exports; the snapshot written on closing leaves them off.

## Consequences

- One file holds everything for the appointment, and a printout can be matched row by row to its receipts.
- The bundle can grow large with many scans; it is written only when asked for and never kept by Hamster.

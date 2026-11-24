# 0091. The export picks receipts and other documents separately

## Status

Accepted (2026-11-24). Hamster's own. Amends 0086.

## Context

Export Tax Year offered the report alone or the report with every PDF behind it. The tax office often asks only
for the documents that explain one fact, such as a social insurance demand and its interest, without the
invoices behind the Kennzahlen, or the other way round.

## Decision

- The export sheet lists checkboxes: Summary (always on, can't be turned off), Documents (the receipts behind
  the Kennzahlen and the year's L16) and Other Documents (those set for the year, listed only when the year has
  some). Both are off by default.
- `report::bundle::BundleParts` names the chosen groups; the appendix index lists, and the bundle holds, only
  those. With neither, the export is the report alone, as before.

## Consequences

- Any combination is one export; the numbering of receipts (B) and other documents (A) stays the same whichever
  groups are chosen.

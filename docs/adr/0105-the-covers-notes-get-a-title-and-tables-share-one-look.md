# 0105. The cover's notes get a title, and both tables share one look

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0103 and ADR 0104.

## Context

On the cover, the notes started right under "Angaben" without a heading, so they read as part of the report.
The Kennzahl table ended in a black rule above "Summe Werbungskosten", on top of the light rule under its last
row. A table in the notes had taller rows and indented cells, so it looked unlike the Kennzahl table above it.

## Decision

- The sum row is bold and has no rule of its own; the light rule under the last Kennzahl is the only line.
- Notes on the cover start after a black rule across the page and the title "Sonstige Notizen", with more room
  around them than between the cover's own sections (`report::layout::notes_head`). When rule and title no
  longer fit on the cover, the title opens a new page without the rule.
- A notes table uses the Kennzahl table's geometry (`notes_pdf/table.rs`): rows 17 pt, the head 18 pt on a
  band reaching 4 pt past the margins in 9 pt bold, cells in 9.5 pt, the outer columns' text on the margins.

## Consequences

- Wrapped cells still grow their row by one line height each.

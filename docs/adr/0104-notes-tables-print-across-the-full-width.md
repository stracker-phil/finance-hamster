# 0104. Tables in the notes print across the full width

## Status

Accepted (2026-12-03). Hamster's own. Extends ADR 0100.

## Context

The notes' PDF understood headings, lists and todos, but a Markdown table printed as one paragraph of cells and
pipes. A summary for the tax office on the report's cover (ADR 0103) reads best as a table: what, when, how
much.

## Decision

- The notes' Markdown is read with GitHub tables (`notes_pdf/blocks.rs`, `ENABLE_TABLES`), on the cover and on
  the notes' own pages.
- A table always spans the full width between the margins (`notes_pdf/table.rs`). The columns share it in
  proportion to their content while every cell fits on one line; otherwise each column gets at least its
  longest word and the rest is shared by how much more each would need, and cells wrap within their column.
- The head row is bold on a shaded band and the rows have light rules under them, like the Kennzahl table on
  the cover, at its size (9.5 pt). `:-:` centers a column and `-:` aligns it right.
- A table that runs past the page continues on the next one and repeats its head row there; a head never stays
  alone at the bottom of a page.
- The renderer is split into `notes_pdf/` (`mod.rs` pages and footers, `blocks.rs` Markdown into pieces,
  `place.rs` blocks on pages, `table.rs`).

- Rejected: columns of equal width: an amount column would take as much room as a description.
- Rejected: a table only as wide as its content: the owner wants every table across the full width.

## Consequences

- The editor already highlights tables (GitHub Markdown), so what is typed and what is printed agree.

# 0110. Bundled documents carry the page mark in their page

## Status

Accepted (2026-12-03). Hamster's own. Supersedes ADR 0106's line on bundled documents ("an annotation on white,
like their stamp").

## Context

The report's own footers print their labels muted and their values black, with the page "16 von 23". A free
text annotation, which carried the mark on bundled documents, has one colour, and several side by side don't
keep their spacing: PDFKit draws them wider than AppKit measures and drops a text's leading spaces.

## Decision

- Each page of a bundled document is drawn again into a new one-page PDF with Core Graphics, its stamp and note
  included, and the mark is drawn into it as text at the bottom right, 8 mm from the edges (`platform/pdf/
  footer.rs`, `footed`). AppKit measures and draws the pieces alike, so the mark reads as on the report's pages.
- Every page mark reads `Name · Steuernr … · SV-Nr … · 3 von 9`, the labels, the dots and `von 9` muted
  (`page_mark`).
- A page Core Graphics can't draw goes in as before, without the mark.

## Consequences

- A bundled document's stamp and note are part of its pages, no longer annotations that can be moved or removed.

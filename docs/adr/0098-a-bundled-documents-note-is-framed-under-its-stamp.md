# 0098. A bundled document's note is framed under its stamp

## Status

Accepted (2026-11-28). Hamster's own. Refines ADR 0089.

## Context

The bundle labelled a document's first page with one bold text box: its stamp, then its note. The box was as
wide as its longest line and ended at the page's right edge, so a long note moved the stamp, and the note
looked like part of the stamp, or of the document.

## Decision

- The stamp (`B3 · KZ 720`, `A2 · Anlage`) is its own annotation, Helvetica-Bold 11 pt on white, its text's
  right edge 8 mm from the page's top right corner, in line with the note box and the page mark, with or without
  a note.
- A note sits in a white box under it: 70 mm wide, a 0.5 pt grey frame, 2.5 mm padding, a 5 pt grey heading
  "NOTIZ", then the note in Helvetica 8.5 pt, broken to the box (`platform::pdf::label`, `wrap_note`), at most
  six lines as before.

## Consequences

- Every labelled page is a stamp annotation; a note adds a square annotation and two free texts.

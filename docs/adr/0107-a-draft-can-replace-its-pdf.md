# 0107. A draft can replace its PDF

## Status

Accepted (2026-12-03). Hamster's own.

## Context

A scan with a blank second page was added, given its bank line, item and note, and finished before anyone
noticed. Editing the PDF inside Hamster would be a feature of its own; adding the cleaned file as a new
document would lose the links, the facts and the history.

## Decision

- A draft's page offers Replace PDF… beside Exclude Document… (`documents/replace.rs`, `document_replace_pdf`):
  a file panel picks another PDF, and the document keeps every fact, link and note and takes the new file, hash
  and original name. A finished document shows the button disabled ("Unlock the document to replace its PDF"):
  finished documents stay locked, and a closed year refuses the change in the write path (ADR 0048).
- The new file goes beside the old one (`docs/<year>/<date>-<vendor>-2.pdf`); the old file stays where it is,
  untouched. The change is one undoable op, so undo and redo only swap the stored path and hash, and both files
  exist either way.
- The PDF is refused when it isn't one, is the document's own file already, or belongs to another document.
- The preview reloads when the stored path changes.

- Rejected: moving the old file aside and writing the new one under its name: undo would point the document at
  bytes that are no longer the ones its hash names.
- Rejected: editing pages in Hamster: more code than the case needs; any PDF tool removes a page.

## Consequences

- A replaced file stays on disk next to the new one; nothing disappears by accident.

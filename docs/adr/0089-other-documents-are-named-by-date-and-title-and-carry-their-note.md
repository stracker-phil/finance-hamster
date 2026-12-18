# 0089. Other documents are named by date and title and carry their note into the bundle

## Status

Accepted (2026-11-21). Hamster's own. Extends 0056 and 0091.

## Context

An other document's PDF kept the name it was imported with, so the data folder read like the downloads folder it
came from. Several other documents can belong to one fact (a demand and the interest charged on it), and the tax
office should read the total without adding them up. The note field held that summary but stayed in the app.

## Decision

- An other document's PDF lives at `docs/other/<yyyy-mm-dd>-<title>.pdf`, or `docs/other/<title>.pdf` without a
  date, the title as a slug. As with invoice drafts, edits never change the `file` column: after every edit, undo
  and redo, and once when a profile opens, `others::files::relocate` moves the files in an op of its own, never
  onto a file another other document holds.
- In the Summary and Documents bundle, the other documents follow by date, oldest first. A non-empty note is
  printed under the document's row in the appendix index and in the label on its first page, at most six lines.
- An invoice's note goes into the report too (changed 2026-12-18; it first stayed out as the owner's own remark):
  under each row its receipt proves in the Einzelaufstellung, in the summary and the bundle alike, and in the
  label on the receipt's first page, at most six lines each.

## Consequences

- The folder sorts the way the documents happened, and a renamed document renames its file.
- A note on a document set for the export, or on an invoice of the year, reaches the tax office; it is written for
  them.

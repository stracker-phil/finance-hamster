# 0103. Notes above the first rule go on the export's cover

## Status

Accepted (2026-12-03). Hamster's own. Supersedes the export line of ADR 0100 (a closed year's notes as its
archived PDF); refines ADR 0099 (the cover may carry the owner's notes besides what to enter).

## Context

Some of a year's costs are not Werbungskosten, such as business expenses that arrive after a business has
closed, and so never show on the report's cover. The tax office should still see them on the first page.
The cover usually has half a page free under the answers.

## Decision

- When Export Tax Year includes the notes, the year's Markdown is split at its first horizontal rule
  (`year/report/notes_pdf.rs` `split`, pulldown-cmark's `Rule`, so a setext heading's `---` underline is no
  rule):
  - above the rule: on the cover, under "Angaben" and "Noch offen", rendered like the notes' pages
    (`layout::pages`, `notes_pdf::flow`); what doesn't fit continues on the next pages, before the detail
    table, with the report's footer;
  - below the rule: the notes' own pages at the end, as before;
  - no rule: all of it on the cover and no notes pages; a rule on the first line: no cover part.
- The status line stays on the first page however far the notes run.
- The closing snapshot's report has no notes on its cover; it is the record of the Kennzahlen.
- A closed year's export renders both parts from its text instead of the archived notes PDF. The text is
  locked with the year, so it is what the PDF was made from.
- The notes editor names the split at the end of the first rule's line ("Darüber: Deckblatt des Exports ·
  Darunter: letzte Seiten").

- Rejected: a second text field for the cover: a schema change and a second editor for what one Markdown text
  with a rule already says.
- Rejected: only an explicit rule puts notes on the cover: the owner wants short notes without a rule on the
  cover.
- Rejected: cutting the cover part to the free space with "Fortsetzung im Anhang": a summary for the tax office
  should not stop mid-sentence.

## Consequences

- Older notes that use a rule as a divider move their first part onto the cover when exported with the notes.
- The archived notes PDF is still what a closed year shows in the app.

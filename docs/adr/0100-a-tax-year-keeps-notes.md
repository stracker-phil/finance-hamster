# 0100. A tax year keeps notes, archived as a PDF when it closes

## Status

Accepted (2026-11-28). Hamster's own. Supersedes `style-src-elem 'self'` of 0017. Its export line superseded by
0103.

## Context

Around each Arbeitnehmerveranlagung there are things Hamster doesn't keep: todos, where an invoice came from,
expenses outside the Werbungskosten, questions for the tax office. They belong to the year, and sometimes into
its export.

## Decision

- Each tax year has one note in Markdown (`year_notes`, `year/year_notes.rs`), the fourth view of the tax year
  page, "Notes". The editor is CodeMirror with the syntax dimmed, as in Daybook's quick notes: ⌘B, ⌘I, ⌘U
  (`<u>…</u>`, which Markdown lacks) and ⌘L for a todo; a click on a todo's box ticks it. It saves a moment
  after typing stops and when it loses focus; each save is an undoable op.
- Frozen history: a closed year's notes can't change. Closing writes them as a PDF
  (`snapshots/<year>-notes.pdf`, `snapshots.notes_file`, rendered by `year/report/notes_pdf.rs` with
  pulldown-cmark), and the closed year shows that PDF instead of the text. Reopening edits the text again; the
  next closing keeps a new PDF.
- Export Tax Year offers "Notes" as a fourth choice when the year has notes; they come last, as the archived
  PDF for a closed year.

## Consequences

- CodeMirror mounts its styles as `<style>` elements, so the CSP allows inline style elements
  (`style-src-elem 'self' 'unsafe-inline'`), as Daybook's does; scripts stay `'self'` only.

- The report's PDF writer gains the oblique Helvetica faces for italic text.
- A year closed before this decision shows its notes as "none kept" until it is reopened and closed again.

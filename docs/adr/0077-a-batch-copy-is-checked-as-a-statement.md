# 0077. Batch statements split into one PDF each, each copy checked as a statement

## Status

Accepted (2026-11-19). Hamster's own.
Changed 2026-11-19: a copy is checked by reading it as a statement; 0076 required the same text.

## Context

The bank exports many statements as one PDF, one after another; a statement can span several pages and the
statements need not be in order. Hamster keeps one PDF per statement: the Statement page, page references on
lines and the file name all assume it. PDFKit writes a statement's pages anew when it copies them out of a
batch, and the layout may then read the same labels at a slightly different height.

## Decision

- A page whose header prints the balances (`Parser.starts`) begins a statement; `parse::split` cuts the file
  there. A file with one start imports as before.
- Each statement is read and checked like a single file and copied into a PDF of its own pages
  (`Pdf::extract`), stored as `statements/<year>/<account>-<nr>.pdf`.
- The copy is read as a statement and must equal the one read from the batch in everything but the lines' row
  numbers: IBAN, number, period, balances, sums and every line's date, amount, text and details. The statement
  read from the copy is the one stored, so line references point into the file Hamster keeps.
- The whole file is refused when one statement can't be read, doesn't add up, names an unknown IBAN or its copy
  differs. Statements already imported (same account and number) are left out and named in the Import sheet.
- The Import sheet sums the batch up; Import stores every statement as one op, undone in one step.

- Rejected: requiring the copy to read back the same text as its pages in the batch (0076): a different line
  break refused every import of a real batch.

## Consequences

- The stored PDFs hold the bank's pages, but their bytes are PDFKit's and differ on every run: a batch's
  duplicates are found by account and number, not by file hash. The batch file itself isn't kept.
- A copy that loses or changes anything the statement says is still refused; a different line break is not.

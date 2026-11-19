# 0076. Batch statements split into one PDF each

## Status

Accepted (2026-11-19). Hamster's own.

## Context

The bank exports many statements as one PDF, one after another; a statement can span several pages and the
statements need not be in order. Hamster keeps one PDF per statement: the Statement page, page references on
lines and the file name all assume it.

## Decision

- A page whose header prints the balances (`Parser.starts`) begins a statement; `parse::split` cuts the file
  there. A file with one start imports as before.
- Each statement is read and checked like a single file and copied into a PDF of its own pages
  (`Pdf::extract`), stored as `statements/<year>/<account>-<nr>.pdf`. A copy must read back the same text as its
  pages in the batch, or nothing is imported.
- The whole file is refused when one statement can't be read, doesn't add up or names an unknown IBAN.
  Statements already imported (same account and number) are left out and named in the Import sheet.
- The Import sheet sums the batch up; Import stores every statement as one op, undone in one step.

## Consequences

- The stored PDFs hold the bank's pages, but their bytes are PDFKit's and differ on every run: a batch's
  duplicates are found by account and number, not by file hash. The batch file itself isn't kept.

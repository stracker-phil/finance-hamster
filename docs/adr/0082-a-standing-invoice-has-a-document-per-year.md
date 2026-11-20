# 0082. A standing invoice has a document per tax year

## Status

Accepted (2026-11-20). Hamster's own.

## Context

A standing invoice (Dauerrechnung), such as a desk rent, is issued once and paid every month for years. One
document linked to every payment counts each year's payments in that year, but a document belongs to the tax
year of its payment date: its folder, its items and its lock follow that year. Once that year is closed, the
document can't be unlocked and no later payment can be linked to it, and the same PDF can't be added again.

## Decision

- Each tax year of a standing invoice has its own document from the same PDF. The copies share the file hash,
  so the documents table no longer requires a unique hash; adding a PDF that is already here is still refused.
- "Continue in <next year>…" on the document page asks first, then adds next year's draft: a copy of the PDF in
  that year's folder, the same vendor, item (when that year's rules offer it), work share, note and invoice
  facts, paid from January 1 on. It is offered while the next year has no copy of the PDF.
- Every copy lists the other years that use the PDF, each opening its document.
- Two documents never share a file: moving a draft's file never lands on a file another document holds.

## Consequences

- Each year's copy collects that year's payments, is finished with its year and closes with it.
- Linking a payment from another year to a copy is still possible while both years are open.

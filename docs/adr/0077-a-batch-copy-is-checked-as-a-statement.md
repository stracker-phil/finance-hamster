# 0077. A batch copy is checked as a statement

## Status

Accepted (2026-11-19). Hamster's own. Supersedes 0076's check that a copy reads back the same text.

## Context

PDFKit writes a statement's pages anew when it copies them out of a batch. In a real batch, the copy placed two
header labels at a slightly different height, so the layout read them as two lines instead of one: the text
differed although the statement was the same, and every import was refused.

## Decision

- The copy is read as a statement and must equal the one read from the batch in everything but the lines' row
  numbers: IBAN, number, period, balances, sums and every line's date, amount, text and details.
- The statement read from the copy is the one stored, so line references point into the file Hamster keeps.

## Consequences

- A copy that loses or changes anything the statement says is still refused; a different line break is not.

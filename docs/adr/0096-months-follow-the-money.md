# 0096. The Months view follows the money

## Status

Accepted (2026-11-28). Hamster's own.

## Context

The tax year's Months view placed each document once, under its first payment in the year. For tax purposes the
money's flow counts, and a batch or standing invoice paid in twelve monthly lines showed its whole year in one
month.

## Decision

- A document with linked lines in the year shows once per line in the Months view, in the month of the line's
  value date, with what that line counts at the document's work share (`year::payments`). The last line takes
  the rounding, so the lines add up to the document's counted amount and every month total sums to the
  Kennzahl totals.
- Documents without lines, amounts, trips and decided lines stay as before; the Categories and FinanzOnline
  views still show each document once.

## Consequences

- A document can appear several times in one month when several of its lines fall in it.

# 0085. The tax year report is German and lists every Kennzahl

## Status

Accepted (2026-11-20). Hamster's own.

## Context

The summary PDF was one list of the Kennzahlen with rows, in the UI language, without page numbers or a
table. It is what the owner takes to the tax office and files for seven years, so it has to read like a form:
the values to enter at a glance, the rows behind them, and a clear mark when the year isn't final.

## Decision

- The report is always German with FinanzOnline's number format (`1228,40`), whatever the UI language.
  Amounts in running text read `1.480,00 EUR`; the PDF's standard fonts draw "€" into the text after it.
- Page 1 lists every Kennzahl in FinanzOnline's order, `0,00` where nothing counts, the sum, the answers the
  values rest on and the rules' filing notes for Kennzahlen with an amount. It names only Werbungskosten.
- The following pages list each row behind a Kennzahl, oldest first, with a subtotal per Kennzahl and a
  receipt number (B1, B2, …) for each PDF that proves a row; a PDF behind several rows keeps one number.
- An exported open year says VORLÄUFIG on every page and lists what is still open; the snapshot written on
  closing says when it was closed.
- No refund estimate (ADR 0065) appears in it.
- Every figure comes from the tax year page's own calculation, so the report and the app never disagree.

## Consequences

- The report reads the same for every owner and every tax office visit, and a printed stack can be put back
  in order by its page numbers.
- English owners get a German report; it is meant for the Austrian tax office.

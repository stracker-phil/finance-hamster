# 0083. The line picker offers the document's year

## Status

Accepted (2026-11-20). Hamster's own.

## Context

A payment counts in the year its money left the account (Abflussprinzip), and a document belongs to the tax
year of its payment date. The bank-line picker searched every year, so a search for a monthly payee listed the
same amount from several years, and with standing invoices (ADR 0082) each year has its own document anyway.

## Decision

- A document with a payment date offers only that calendar year's lines, as suggestions and in the search; the
  search field names the year. A document without a payment date still offers every year.
- Only the picker narrows: linking a line of another year stays possible, for example a refund that arrives in
  the next year, by changing the payment date first.
- Continue on a standing invoice opens the new year's draft right away, so that year's payments can be linked.

## Consequences

- Searching a payee lists one year's payments, fewer and unambiguous.
- A refund received in the following year counts in that year; to link it to last year's invoice, the invoice's
  payment date has to move to the refund's year.

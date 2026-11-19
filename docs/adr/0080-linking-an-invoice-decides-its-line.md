# 0080. Linking an invoice decides its line

## Status

Accepted (2026-11-19). Hamster's own.

## Context

An invoice linked to the bank line that paid it counted for ANV, but the line itself stayed undecided: Review
and the Account page still showed it as waiting, and nothing on the line said which invoice it paid.

## Decision

- Linking an invoice (when it is added for a line, or later on its page) decides a line still waiting as ANV on
  the invoice's item, recorded with the invoice's id. A line decided before keeps its decision, such as a
  subscription charge with its monthly invoice.
- The decision follows the invoice's item; clearing the item, unlinking or deleting the invoice takes it back.
- The Account page marks a line that pays a document, and its change sheet opens that document.

## Consequences

- The year still counts the invoice, not the line: a linked line is never counted on its own.
- Links made before this change keep their undecided line until it is linked again or decided in Review.

# 0081. A counting invoice owns its line's decision

## Status

Accepted (2026-11-19). Hamster's own.
Changed 2026-11-20: the invoice claims its lines on every change; 0080 decided a waiting line only when the
invoice was linked.

## Context

An invoice linked to the bank line that paid it counted for ANV, but the line itself stayed undecided: Review
and the Account page still showed it as waiting, and nothing on the line said which invoice it paid. Deciding
the line only at the moment of linking left lines waiting, or showing a decision from an invoice that no longer
counted, whenever things happened in another order.

## Decision

- An invoice that counts (not excluded) and has an item claims each line linked to it: ANV on its item. Of two
  invoices on one line, the one linked first claims it.
- The claim is one input of the rules' recompute: a subscription charge comes first (an invoice is its evidence),
  then the claim, then the rules. The owner's own decisions stay.
- Every change that moves a claim settles the invoice's lines again in the same op: linking, unlinking, a new or
  cleared item, excluding, restoring and deleting the invoice. A rule change recomputes claimed lines too.
- A line decided by hand records no invoice, so the invoice can no longer take it back or change it.
- A line counts on its own unless it pays an invoice that counts; a line paying only an excluded invoice counts
  as decided, and the line picker offers it again.
- The Account page marks a line that pays a document, and its change sheet opens that document.

- Rejected: deciding a waiting line only when the invoice is linked, and keeping any earlier decision (0080,
  2026-11-19): lines linked before the invoice had an item, rule-decided lines and lines of an excluded or
  replaced invoice ended up wrong, and unlinking deleted a hand change that kept the invoice's id.

## Consequences

- A line linked to a counting invoice with an item never waits in Review, whatever order things happened in.
- Lines decided by a rule before they were linked move to the invoice's item at the next recompute.
- Changing a linked line by hand detaches it from the invoice's item; the invoice still counts in the year.
- The year counts the invoice, not the line: a linked line is never counted twice.

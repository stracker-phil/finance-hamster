# 0081. A counting invoice owns its line's decision

## Status

Accepted (2026-11-20). Supersedes 0080's rules for keeping the decision. Hamster's own.

## Context

ADR 0080 decided a waiting line when an invoice was linked, but only at that moment. A line linked before the
invoice had an item, a line a rule had decided, and a line whose invoice was excluded or replaced all ended up
waiting in Review or showing a decision from an invoice that no longer counted. A change by hand on a linked
line kept the invoice's id, so unlinking the invoice later deleted the owner's choice.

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

## Consequences

- A line linked to a counting invoice with an item never waits in Review, whatever order things happened in.
- Lines decided by a rule before they were linked move to the invoice's item at the next recompute.
- Changing a linked line by hand detaches it from the invoice's item; the invoice still counts in the year.

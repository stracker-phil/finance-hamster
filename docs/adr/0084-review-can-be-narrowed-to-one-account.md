# 0084. Review can be narrowed to one account

## Status

Accepted (2026-11-20). Hamster's own.

## Context

Review showed every account's waiting lines in one queue. Opening a waiting line from one account's page and
deciding it moved on to the next line of any account, so working through one account meant skipping the others.

## Decision

- Review's route carries an optional account. A pop-up button above the card chooses it: All Accounts (the
  default) or one of the accounts with waiting lines. It shows once there are two such accounts or one is chosen.
- Opening a waiting line from an account's page reviews that account; the sidebar, Today and the Accounts
  page open Review for all accounts. Skip, Previous and the next line after a decision stay in the chosen account.
- Rust narrows the queue (`review::queue` takes the account) and counts the waiting lines of the other
  accounts; once the chosen account is done, Review offers "Review All Accounts (N)".
- The choice belongs to the route, not to the session: Back and Forward return to it, a new visit starts with all.

## Consequences

- One account can be reviewed to the end without the others' lines in between.
- The choice is easy to miss on the next visit, since it isn't remembered; the button above the card shows it.

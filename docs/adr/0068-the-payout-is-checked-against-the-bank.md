# 0068. The payout is checked against the bank statements

## Status

Accepted (2026-11-19). Hamster's own. Extends the payslip checks of 0064.

## Context

The payout on a payslip is what should arrive on the account, and Hamster has the statements. A typo, a payslip
filed under the wrong month or a salary that arrived short would show as a difference, and the Payslips list can
then tell at a glance which months are confirmed and which still need a look or a statement.

## Decision

- The payout (as typed, else its default) is checked against the credits between the 15th of the payslip's month
  and the 14th of the next, both included. Transfers between own accounts don't count.
- ✓ when one credit equals it to the cent, or two from the same sender add up to it.
- The employer is the sender (IBAN, else name) of the most single exact matches over all payslips, learned without
  setup and never stored.
- ⚠ otherwise, and the tooltip says why:
  - no statement covers the window yet (the employer's accounts once known, else any account, end to end; a
    statement directly following the one before covers the quiet days between them, as on the Statements page);
  - the employer paid another amount in the window;
  - no credit of that amount came.
- No mark for the annual payslip (it has no payout, 0067) or a payslip without a payout.
- The mark sits beside the payout field and beside the payout in Dokumente → Lohnzettel. It changes nothing and
  adds no Today step.

## Consequences

- A payout left to its default (the net) gets ⚠ when deductions after the net make the real payout differ;
  typing the payout clears it.
- A payslip whose month isn't covered by a statement yet shows ⚠, so the list doubles as a reminder to import.

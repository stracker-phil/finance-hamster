# 0109. A profile can go without transactions

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0060 (profiles).

## Context

A new profile had to add a bank account before anything else: the first run asked for it. A second person may
only need documents, the L16 and the tax year, no statements and no subscriptions.

## Decision

- Each profile has the setting `transactions` (`Settings.transactions`, on by default, kept in the profile's half
  of the settings).
- The first run offers "Set Up Without Transactions" beside the account form; it turns the setting off, and the
  app opens without an account.
- Off, the sidebar leaves out Subscriptions and Accounts; documents, the tax years and Settings stay as they are.
- Settings → Accounts holds the switch. It can always be turned on; turning it off is refused while the profile
  has a bank account (`update_settings`), so a profile with statements never hides them.

- Rejected: hiding transactions by the number of accounts alone: an empty profile would then mean "not set up
  yet" and "not wanted" at once, and the first run couldn't tell them apart.

## Consequences

- Commands that reach statements or subscriptions (the palette, the menu bar) still work; their pages are empty.

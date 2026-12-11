# 0117. Fetched ECB reference rates

## Status

Accepted (2026-12-04). Hamster's own. Supersedes ADR 0016 in part: this is the app's one network request.
Family decision `network-policy`, option "Listed hosts" with one host.
2026-12-11: the agent is https only and follows no redirect; a clippy fence keeps ureq inside `rates::refresh`.

## Context

Some invoices are paid in a foreign currency without a euro conversion, such as from a US dollar balance at a payment service.
Only the euro amount counts, so the owner converts it at the ECB reference rate of the payment day and looked
the rate up by hand. Rates bundled with each release would run out between releases, and releases are rare.

## Decision

- **The app fetches the ECB's reference rates itself** with ureq from `data-api.ecb.europa.eu` (`rates.rs`):
  every currency since 2020 the first time (about 3 MB), then only the days after the newest it has. It tries
  at start and, while today's rates are missing, at most every three hours. The request carries only that date.
- The rates are kept in `rates.csv` in the config folder, shared by every profile, and work offline.
- **A document shows the rate** under its invoice amount when the invoice currency isn't EUR and it has a
  payment date, else an invoice date: "ECB reference rate of 22 Jan 2026: 1 EUR = 1.1720 USD · 48.00 USD ≈
  €40.96". On a day without a quote (weekend, holiday) the last quote of the week before counts, with its own
  date, once a fetch after that day confirmed no newer quote. Until then it says "No ECB rate for … yet".
- The rate is shown, not applied: the Paid amount stays what the owner enters or the bank lines give.
- Settings → Privacy & Data names the host; `no_network.rs` still bans every other network crate.
- The agent is https only and follows no redirect, so the host cannot forward the request elsewhere.
  `src-tauri/clippy.toml` (`disallowed-types`, `disallowed-methods`) fails lint on any ureq use outside
  `rates::refresh`. A failed fetch is logged by status code or class, never its URL.

- Rejected: rates bundled with each release: they stop at the release day.
- Rejected: a separate download job or a manual import: more moving parts for the same request.

## Consequences

- The ECB sees the Mac's IP address once a day; nothing of the owner's data leaves the Mac.
- A new host still needs an ADR and a row in `docs/adapting.md` → Network hosts.

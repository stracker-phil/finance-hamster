# 0117. No network except the fetched ECB reference rates

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `network-policy`, option "Listed
hosts" with one host); reference implementation: TimeTracker ADR 0013.
Changed 2026-12-04: the ECB reference rates are the app's one network request; 0016 had no network at all.
Changed 2026-12-11: the agent is https only and follows no redirect; a clippy fence keeps ureq inside
`rates::refresh`.

## Context

Hamster's first principle is privacy: bank statements and invoices never leave the Mac. Some invoices are paid
in a foreign currency without a euro conversion, such as from a US dollar balance at a payment service. Only
the euro amount counts, so the owner converts it at the ECB reference rate of the payment day and looked the
rate up by hand. Rates bundled with each release would run out between releases, and releases are rare.

## Decision

- **Nothing else goes out.** No telemetry, update check or crash upload. PDF text is read on the Mac with
  PDFKit. The webview reaches only IPC (`connect-src ipc: http://ipc.localhost`). Hamster is not sandboxed
  (ADR 0017), so the guarantee comes from having no other network code, checked by `tests/no_network.rs`
  (which bans the other network and updater crates; the resolved tree holds ureq and its TLS, rustls) and by a network monitor before release.
- **The app fetches the ECB's reference rates itself** with ureq from `data-api.ecb.europa.eu` (`rates.rs`):
  every currency since 2020 the first time (about 3 MB), then only the days after the newest it has. It tries
  at start and, while today's rates are missing, at most every three hours. The request carries only that date.
- The rates are kept in `rates.csv` in the config folder, shared by every profile, and work offline.
- **A document shows the rate** under its invoice amount when the invoice currency isn't EUR and it has a
  payment date, else an invoice date: "ECB reference rate of 22 Jan 2026: 1 EUR = 1.1720 USD · 48.00 USD ≈
  €40.96". On a day without a quote (weekend, holiday) the last quote of the week before counts, with its own
  date, once a fetch after that day confirmed no newer quote. Until then it says "No ECB rate for … yet".
- The rate is shown, not applied: the Paid amount stays what the owner enters or the bank lines give.
- Settings → Privacy & Data names the host, without claiming macOS blocks anything else.
- The agent is https only and follows no redirect, so the host cannot forward the request elsewhere.
  `src-tauri/clippy.toml` (`disallowed-types`, `disallowed-methods`) fails lint on any ureq use outside
  `rates::refresh`. A failed fetch is logged by status code or class, never its URL.

- Rejected: no network at all (0016, 2026-11-13): the owner looked every rate up by hand.
- Rejected: rates bundled with each release: they stop at the release day.
- Rejected: a separate download job or a manual import: more moving parts for the same request.
- Rejected: App Sandbox to remove the network entitlement: the family rejects it (`hardened-runtime`).

## Consequences

- The ECB sees the Mac's IP address once a day; nothing of the owner's data leaves the Mac.
- A new host needs a change to this record and a row in `docs/adapting.md` → Network hosts.

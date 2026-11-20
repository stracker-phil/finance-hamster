# 0088. The report is headed as the Arbeitnehmerveranlagung

## Status

Accepted (2026-11-20). Hamster's own. Supersedes the number format and the cover of 0085.

## Context

The first report was titled "Werbungskosten <year>" with "Zusammenfassung für die Steuererklärung" below,
printed amounts without thousands separators as FinanzOnline wants them typed, and started with the export date.
An employee's return is the Arbeitnehmerveranlagung on form L1; the Werbungskosten are one part of it. On paper,
`12345,60` reads worse than `12.345,60`, and the date matters less than whose return it is.

## Decision

- The cover's headline is "Arbeitnehmerveranlagung <year>", with "Werbungskosten · Formular L1" under it, then
  the owner's name and tax number, all centered. The export or closing date and the rules version stand small in
  the top right corner.
- The Kennzahlen follow under "Kennzahlen für FinanzOnline"; every amount in the report has grouped thousands and
  a decimal comma (`12.345,60`), without a currency sign.
- Footers read "Arbeitnehmerveranlagung <year> · Werbungskosten", with VORLÄUFIG while the year is open; the
  exported file is named "Arbeitnehmerveranlagung <year>.pdf" (with documents: "… mit Belegen.pdf").

## Consequences

- The cover names the return, the person and the year at a glance.
- Amounts are typed into FinanzOnline without the dots; the app's copy buttons still copy the plain value.

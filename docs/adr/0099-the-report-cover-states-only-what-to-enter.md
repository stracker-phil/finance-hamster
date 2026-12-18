# 0099. The tax year report is German, headed as the Arbeitnehmerveranlagung, and its cover states only what to enter

## Status

Accepted (2026-11-20). Hamster's own.
Changed 2026-11-20: the cover is headed as the Arbeitnehmerveranlagung and amounts have grouped thousands; 0085
printed "Werbungskosten <year>" and plain `1228,40`.
Changed 2026-11-28: the cover has no header, hints or VORLÄUFIG band (0088); one status line says how final it
is, and one table lists rows and documents.
Changed 2026-12-04: the cover lists the Kennzahlen in the form's order (ADR 0114) and only those with an amount
(ADR 0115).
Changed 2026-12-18: a document's payments are listed under its row when there are several or the invoice
is in another currency.

## Context

The report is what the owner takes to the tax office and files for seven years, so it has to read like a form:
the values to enter at a glance, the rows behind them, and how final it is. An employee's return is the
Arbeitnehmerveranlagung on form L1; the Werbungskosten are one part of it. Everything on the cover should be
what goes into FinanzOnline.

## Decision

- The report is always German, whatever the UI language. Every amount has grouped thousands and a decimal comma
  (`12.345,60`), without a currency sign; amounts in running text read `1.480,00 EUR`.
- The cover's headline is "Arbeitnehmerveranlagung <year>", with "Werbungskosten · Formular L1" under it, then
  the owner's name, tax number and SV-Nummer (ADR 0110), all centered. The Kennzahlen follow under "Kennzahlen
  für FinanzOnline", with the sum and the answers the values rest on. It names only Werbungskosten.
- The cover has no header and no hints; the estimate notes stay in the app's FinanzOnline view. One line above
  its footer says when and by which rules it was made and how final it is: "Exportiert am <day> · Regelwerk
  <version> · Steuerjahr abgeschlossen" or "… · Entwurf"; a closing snapshot says "Abgeschlossen am <day> ·
  Regelwerk <version>". An open year's export lists what is still open.
- The following pages, the Einzelaufstellung (`year/report/details.rs`), list each row behind a Kennzahl, oldest
  first, with a subtotal per Kennzahl and a receipt number (B1, B2, …) for each PDF that proves a row; a PDF
  behind several rows keeps one number. In a bundle (ADR 0091) it gets a "Seite" column with each receipt's
  first page and ends in a group "Weitere Dokumente": the L16 and the other documents with their code, page and
  note. There is no separate index.
- Under a document's row the table lists its bank lines in the year, each with its day and what left the
  account, when its date and amount alone don't explain the total: with several payments, or an invoice in
  another currency, which then leads the line (`Rechnung 120,00 USD · Zahlung (EUR): 05.03. 111,42`). Such a
  row's date is printed smaller.
- The exported file is named "<year>-ANV-summary.pdf", with documents "<year>-ANV-with-documents.pdf".
- No refund estimate (ADR 0065) appears in it. Every figure comes from the tax year page's own calculation, so
  the report and the app never disagree.

- Rejected: the report in the UI language: it is meant for the Austrian tax office.
- Rejected: "Werbungskosten <year>" as the title and amounts without grouping, as typed into FinanzOnline (0085,
  2026-11-20): on paper `12345,60` reads worse, and the return is the Arbeitnehmerveranlagung.
- Rejected: a header with the export date and rules, a VORLÄUFIG band and "Hinweise" from the estimate notes
  (0088, 2026-11-20): they read as doubts about whether the values are final.
- Rejected: an "Anhang" index beside the Einzelaufstellung (ADR 0091, 2026-11-20): it listed nearly the same
  receipts twice.

## Consequences

- The cover names the return, the person and the year at a glance; English owners get a German report.
- Amounts are typed into FinanzOnline without the dots; the app's copy buttons still copy the plain value.
- A receipt behind several rows shows the same page on each; the report alone keeps its table without the Seite
  column.

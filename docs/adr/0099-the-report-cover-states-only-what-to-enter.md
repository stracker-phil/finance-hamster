# 0099. The tax year report is German, headed as the Arbeitnehmerveranlagung, and its cover states only what to enter

## Status

Accepted (2026-11-20). Hamster's own.
Changed 2026-11-20: the cover is headed as the Arbeitnehmerveranlagung and amounts have grouped thousands; 0085
printed "Werbungskosten <year>" and plain `1228,40`.
Changed 2026-11-28: the cover has no header, hints or VORLÄUFIG band (0088); one status line says how final it
is, and one table lists rows and documents.
Changed 2026-12-04: the cover lists the Kennzahlen in the form's order (ADR 0114) and only those with an amount
(ADR 0115).
Changed 2026-12-18: notes and a document's payments are gray sub-rows on the table's columns.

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
- The table stays a grid: every text of a row starts in its column, every row has one size, and the date column
  holds only the dates of rows, so each date there starts a new one. A document is listed under its own date
  (the payment date set on it), even when its first bank line came later. Under a row come its sub-rows, the same
  size in gray, in the same columns: the receipt's note (from the Beschreibung column on, at most six lines),
  then one row per bank line of a document in the year, also a single one: "Zahlung am 07.01." (or
  "Rückzahlung am") in the Beschreibung column, the year implied by the report, and what left the account in
  the Details column, right-aligned at one edge and without a currency, as every amount of the report is in EUR. The Betrag column keeps only each row's total. A document paid through bank lines shows in its
  Details only what the payments don't say: an invoice in another currency (`Rechnung 105,60 USD`) and the work
  share (`60 % beruflich`).
- Rejected (2026-12-18): the payments as one wrapped line under the row, only for several payments or another
  currency; and sub-rows indented under the title, or smaller: they broke the columns; the payment date in the date column, which hid where a row starts.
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

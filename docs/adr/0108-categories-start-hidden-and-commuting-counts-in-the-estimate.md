# 0108. Categories start hidden per profile; commuting counts in the estimate

## Status

Accepted (2026-12-03). Hamster's own. Refines ADR 0053 (hiding), ADR 0065 (the estimate) and ADR 0047 (no
links: this opens a web page, not Hamster).

## Context

A second profile, for an employee who commutes, needs the Pendlerpauschale and the Pendlereuro. The rules hid
them with `visible: false`, which hides an item everywhere and can only be undone by editing the rules, making
them the owner's version. One item held both Kennzahlen (718/916) as one amount. The refund estimate counted
only Werbungskosten above the Pauschale, while the Pendlerpauschale comes on top of the Pauschale and the
Pendlereuro lowers the tax itself. The yearly sums come from the BMF Pendlerrechner, a web page.

## Decision

- **Starts hidden:** an item with `startsHidden` is off in every year's Categories view until the owner shows
  it in Choose Categories; the built-in rules mark the Pendlerpauschale, the Pendlereuro, the second household,
  the home office room and trips home that way instead of `visible: false`. A `hidden_items` row now means
  "switched away from the rules' default" (`year/hidden.rs`): it hides an item, or shows one that starts
  hidden. A new year still copies the rows.
- **Hidden and empty stays out:** the FinanzOnline view and the exported report leave out a Kennzahl that is
  hidden for the year and has nothing in it (`filing_order`); with an entry it is listed as before.
- **Two commuting items:** `commuting` is KZ 718 Pendlerpauschale, the new `commuter-euro` KZ 916 Pendlereuro;
  each takes the year's sum from the Pendlerrechner as an amount, its printout as optional evidence, and a note
  that the employer may have counted it already (form L 34).
- **How an amount counts** (`counts` in the rules): `werbungskosten` (default; the Pauschale covers it up to
  its amount), `besidesPauschale` (Pendlerpauschale: lowers the income on top of the Pauschale) or `taxCredit`
  (Pendlereuro: lowers the tax, at most to 0, and is never part of the Werbungskosten total). The estimate
  (`year/estimate.rs`) works out all three.
- **A link per item** (`link` in the rules, `https://` only): the category and its FinanzOnline row show it,
  and `year_open_link` hands the URL to macOS (`/usr/bin/open`), so the browser loads the page and Hamster
  makes no request (ADR 0016).
- The built-in examples are broader (Berufskleidung, the train ticket to a course, car trips to a course).

- Rejected: two yearly amounts worked out in Hamster from the distance and days: the Pendlerrechner's result
  is binding, and it already gives the sums.
- Rejected: the Pendlereuro as Werbungskosten: it is an Absetzbetrag, so the total and the estimate would be
  wrong.

## Consequences

- Rules versions 2025 v6 and 2026 v7. An owner's version keeps its `visible: false` items hidden everywhere.
- The owner's FinanzOnline view and report no longer list empty Kennzahlen of hidden categories.

# Hamster rules files

One JSON file per tax year: `rules-<year>.json`, validated against `rules.schema.json`. These files are built
into the app (ADR 0051): add a year by adding its file here and to `taxrules::files::BUNDLED`, change one by
editing it here and releasing. Bump `ruleset` (`2026 v4` → `2026 v5`) with every change.

## Lifecycle

| Year state | What happens |
|---|---|
| Open, built-in rules | At launch the year takes on a newer version of its file, after the checks below. |
| Open, the owner's version | A value changed in Settings → Tax Rules (or JSON saved there) made it the owner's. A newer built-in version is offered, never applied by itself. |
| Closed | The year keeps a frozen copy; nothing changes it. |
| Reopened | A year that follows the built-in rules takes on a newer built-in version in the same step. |

- **Start <year>** in Settings begins the next year from its built-in file, or as a copy of the newest year.
- **Import JSON…** in Settings takes a file like these for the year it names: it replaces an open year's rules or
  starts a year that doesn't exist yet (ADR 0054).

## How values are calculated

**Copy value** (what you type into FinanzOnline) per Kennzahl = sum of its entries:

- `documents`: paid amount × work share (100 − `privateShare`, changeable per entry).
  - Above `gwgLimit` with `depreciation`: spread over `usefulLife[assetClass]` years.
  - Bought on or after `halfYearFrom`: the first and last slice count half.
- `trips`: km × the `kilometergeld` rate valid on the trip date.
- `amount`: the number you typed.
- `reportedByOthers`: never counted, shown for information.

**Estimate rules** never change the copy value: the tax office applies them itself. They add one note under the
Kennzahl in the FinanzOnline view that works out what is left. They are applied in this order:

1. `requires`: the question is unanswered → "Enter … first." Below `min` → "won't be accepted".
2. `reduceBy`: the question's amount is subtracted. `reduceByPerUnit`: `perUnit` × the integer answer, counting
   at most `maxUnits`, is subtracted (KZ 169: €3 × home office days, at most 100).
3. `cap`: anything above `amount` is cut. With `carryOver`, the rest counts later.

Adding a new rule type needs code. Everything else is data.

**Rough refund estimate** (ADR 0065): `rates.incomeTax` holds the year's tariff (`brackets`, ascending by
`upTo`, the last without one) and the `verkehrsabsetzbetrag`. It only feeds the line under the tax year's total and
never changes a copy value. Start <year> drops it from a copied draft, since the brackets change every year.

## Starting hidden, how an amount counts, links

- `startsHidden: true`: the item is off in every year's Categories view until the owner shows it there (Choose
  Categories); pickers and the FinanzOnline view still offer it, and an empty, hidden Kennzahl stays out of the
  FinanzOnline view and the report (ADR 0108). `visible: false` still hides an item everywhere.
- `counts`: `werbungskosten` (default), `besidesPauschale` (on top of the Werbungskostenpauschale, like the
  Pendlerpauschale) or `taxCredit` (off the tax itself, like the Pendlereuro; never in the Werbungskosten total).
  Only the refund estimate and the totals read it.
- `link`: `{label, url, de: {label}}`, `https://` only; the item's row opens it in the browser.

## Labels and examples

`name` is the legal name FinanzOnline uses. `label` is the plain name shown while recording, and `examples` says
what belongs there; both have German versions in `de`. Without a `label` the `name` is shown.

## Retired: `ask`

Older files carry `ask` blocks from the retired year check. They still load and are otherwise ignored, except
that an `ask.hint` stands in for missing `examples`.

## Checks before any rules are used (beyond the schema)

New rules are refused with a clear message if:

- a `key` is used twice, or a key that existing entries use was removed or renamed
- an item's `section` doesn't exist in `sections`
- a rule references an unknown `question`
- a `reduceBy` question isn't of type `amount`, or a `reduceByPerUnit` question isn't of type `integer`
- a `depreciation.assetClass` is missing from `usefulLife`
- `kilometergeld` ranges for one vehicle overlap or fall outside `year`
- a `trips` item uses a vehicle with no rate
- an `ask` sits on a hidden item or an item reported by others, or its `question` is empty

## German texts

Questions, items and sections may carry a `de` object with German versions of their texts (`label`, `help`,
`unit`; `name`, `label`, `examples`, `note`). Hamster shows them when its language is German and falls
back to the English field for any that are missing. A `de` text may not be empty: leave it out instead.

## Notes on 2025 v3 and 2026 v4

- Checked on 15 November 2026 against EStG § 16, the BMF L1 field lists and the Kilometergeldverordnung; the sources are in each file.
- The Kennzahlen and amounts are the same in both years. KZ 159 is Arbeitszimmer (hidden); it can't be filed together with KZ 158.
- KZ 158 needs 26 **Telearbeitstage** (called Homeoffice days until 2024), asked as "Home office days". Enter the full amount: the tax office counts €300 a year and the rest in later years.
- KZ 169 is reduced by €3 per Telearbeitstag (at most 100 days): the employer's Telearbeitspauschale plus the difference the tax office grants itself. Hamster works it out from the home office days.
- Kilometergeld for a car is €0.50 per km all year in both years.
- `usefulLife.furniture` is an estimate; Austria has no official table.
- From 2027 the Telearbeitspauschale ends and KZ 158 no longer needs Telearbeitstage. A 2027 file needs those changes.

## Notes on 2025 v6 and 2026 v7

- The Pendlerpauschale (KZ 718) and the Pendlereuro (KZ 916) are two items, each the year's sum from the BMF
  Pendlerrechner, linked from their rows. The Pendlereuro is a `taxCredit` (from 2026 the distance × 6, until
  2025 × 2, as the BMF states it).
- Items most people don't need start hidden instead of `visible: false`.
- Broader examples: work clothing, the train ticket to a course (KZ 722, as the BMF Steuerbuch counts course
  travel among Fortbildungskosten), car trips to a course in the trip log (KZ 721, Kilometergeld).

## Notes on 2025 v7 and 2026 v8

- KZ 274 (Pflichtbeiträge auf Grund einer geringfügigen Beschäftigung, für mitversicherte Angehörige sowie selbst
  einbezahlte Sozialversicherungsbeiträge; BMF L1 field list and Steuerbuch 11.1.3) is an `amount` item that starts
  hidden: one amount per letter from the insurer, each with its PDF. It sits among the Werbungskosten without
  Anrechnung auf das Werbungskostenpauschale, so it counts `besidesPauschale`.

## Background: how the rules changed

Why the rules are data: between 2016 and 2026 the Werbungskosten rules changed almost every year. Verify
against the BMF "Allgemeines Arbeitnehmerveranlagung <year>" sheet and the L1 Ausfüllhilfe.

| Topic | History |
|---|---|
| Kennzahlen | 717, 718/916, 719, 720, 721, 722, 723, 300, 724 long-standing; 169 Digitale Arbeitsmittel and 158 Ergonomisches Mobiliar since 2021; 159 Arbeitszimmer |
| GWG limit | €400 until 2019 · €800 2020–2022 · €1,000 since 2023 |
| Depreciation | above GWG over the useful life (computers 3 years); half a year when bought in the second half |
| Private share, computers | 40 % by practice; VwGH 2025: actual private use counts |
| Homeoffice | 2021–2024 Homeoffice-Pauschale €3/day, max 100 days; 2025–2026 Telearbeitspauschale (reduces KZ 169); abolished from 2027 |
| KZ 158 | €300 a year, needs 26 Telearbeitstage; enter the full amount, the office caps it |
| Kilometergeld | car €0.50 from 2025; bicycle changed on 1 July 2025 |
| Werbungskostenpauschale | €132 a year, automatic |

Sources: [BMF ANV 2025](https://www.bmf.gv.at/dam/jcr:d3ad1562-2905-4195-b08c-22f3780919fc/BMF_Allgemeines_Arbeitnehmerveranlagung_2025.pdf),
[FinanzOnline L1 demo](https://finanzonline.bmf.gv.at/html/demo/L1Werbungskosten_p.html),
[BMF ABC der Werbungskosten](https://www.bmf.gv.at/themen/steuern/arbeitnehmerveranlagung/was-kann-ich-geltend-machen/werbungskosten/abc-der-werbungskosten.html),
[AK OÖ Digitale Arbeitsmittel](https://ooe.arbeiterkammer.at/beratung/steuerundeinkommen/arbeitnehmerveranlagung_schrittfuerschritt/werbungskosten/Digitale_Arbeitsmittel.html),
[KPMG VwGH Notebooks 2025](https://kpmg.com/at/de/media/newsletter/tax-news/2025/05/tn-kmu-vwgh-werbungskostenansatz-bei-notebooks.html),
[GHP Homeoffice ab 2027](https://ghp.tax/2026/09/07/homeoffice-ab-2027-telearbeits-und-arbeitsplatzpauschale-fallen-weg/),
[steuerpedia GWG](https://steuerpedia.at/ratgeber/geringwertige-wirtschaftsgueter-oesterreich),
and the sources listed in each rules file.

# 0051. Tax rules are built-in JSON per year, edited in the app; one copy value per Kennzahl

## Status

Accepted (2026-11-13). Hamster's own. Research behind it: `src-tauri/resources/rules/README.md`, section
"Background: how the rules changed"; format: `rules.schema.json`.
Changed 2026-11-13: a JSON file per year and one copy value per Kennzahl replaced 0038's ruleset editor and
expected value.
Changed 2026-11-15: the rules are built into the app and edited in it; 0040 kept one file per year in the data
folder.

## Context

Between 2016 and 2026 the Werbungskosten rules changed almost every year: new Kennzahlen, items moving between
them, caps, conditions that come and go (26 Homeoffice days), allowances that offset costs, the GWG limit and
Kilometergeld. Hamster must prepare the Werbungskosten part of the L1 and give the numbers to type into
FinanzOnline, while some rules are applied by the tax office, not by the filer. Releases with corrected rules
must reach years already started.

## Decision

- **Rules are data**, one JSON text per tax year, validated against `rules.schema.json`; unknown fields or rule
  types are errors. No rule value is a constant in code; adding a rule type needs code, everything else is data.
- **Items** have a stable `key`, `kz`, `name`, `section`, `kind` (`documents`, `trips`, `amount`,
  `reportedByOthers`), `visible`, `evidence`, optional `privateShare`, `depreciation` (asset class), `vehicle`,
  `estimate`, `note`, `verified`; the plain `label` and `examples` are ADR 0052's. **Questions** are yearly
  numbers (`integer` or `amount`) answered on the tax year page; empty means unanswered.
- **Checks beyond the schema**: duplicate keys, removed or renamed keys that entries use, unknown sections or
  questions, a `reduceBy` question that isn't an amount, a missing asset class, overlapping or out-of-year
  Kilometergeld ranges, a trips item without a rate for its vehicle.
- **Copy value only.** Per Kennzahl: the sum of its rows. Documents count paid × work share (ADR 0095); above
  `gwgLimit` with `depreciation` they are spread over `usefulLife[assetClass]`, and bought on or after
  `halfYearFrom` the first and last slice count half. Trips count km × the Kilometergeld rate valid on the trip
  date; amounts count as typed; `reportedByOthers` never counts.
- **Estimate rules** (`requires`, `reduceBy`, `reduceByPerUnit`, `cap` with optional `carryOver`) never change
  the copy value. They produce one plain note line under the Kennzahl. There is no expected value anywhere.
- **Built-in rules are the default.** `resources/rules/rules-<year>.json` is compiled into the binary
  (`taxrules::files::bundled`). A year starts from its built-in rules once the calendar reaches it. At launch,
  an open year on the built-in rules whose built-in text differs takes it on (`taxrules::adopt_builtin`), with
  the same checks, as one journaled op made by the app (not on the Undo stack); the window says so once. A
  version that fails the checks is kept out and explained in Settings and Status.
- **The owner's version lives in the year row.** `tax_years.rules_source` is `builtin` or `own`. Changing a
  value in Settings → Tax Rules (`taxrules::edit::set_value`) or saving edited JSON (`edit::set_json`) makes the
  year `own`; the ruleset name gains " (own)", and `basedOn` keeps the built-in version. A newer built-in
  version never replaces it: Settings offers it, and "Back to the built-in rules" returns to it. Each is one
  undoable op. A year without built-in rules starts with Start <year>, from a copy of the newest year.
- **A closed year keeps its rules frozen** (ADR 0048). `verified: false` values are counted on Settings → Status.

- Rejected: Kennzahlen and limits as code constants: every year would need a release.
- Rejected: an in-app ruleset editor for every value (0038): structural changes are rare; the JSON editor under
  Advanced covers them with the same checks.
- Rejected: an expected value beside the copy value (0038): two numbers invite copying the wrong one.
- Rejected: one rules file per year in the data folder with Reload, Import, Duplicate and Open in Editor (0040):
  a release with corrected rules changed nothing until the owner reloaded by hand.
- Rejected: watching such a file for changes: the source would still live outside the app.

## Consequences

- Updating the law for everyone means editing the JSON in the repository and releasing; for one installation
  before a release, a value change in Settings.
- An automatic update isn't undone with ⌘Z; to keep older rules, the owner edits the year, which makes it the
  owner's version.
- A key that entries use can never disappear from a later version. A rules folder from earlier versions is left
  untouched and no longer read.

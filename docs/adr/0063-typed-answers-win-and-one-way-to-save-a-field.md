# 0063. A typed answer wins; one way to save a field

## Status

Accepted (2026-11-18). Hamster's own. Replaces the home office answer of ADR 0055 and ADR 0062.
Changed 2026-11-19: the year's L16 with home office days answers over a typed answer (ADR 0067).

## Context

Since 0055 and 0062, as soon as one payslip had home office days, "Your year" showed their sum as the answer
to the `telearbeitstage` question: read-only, counted as answered, and silently ignoring a typed value. In
March the year looked answered with three months of days; the KZ 158 and KZ 169 notes used that partial sum,
and a past year could read "Ready to close" with it. The owner's typed L16 value was never used.

The forms also told the owner different things after a save: one showed an Undo toast, one nothing, one a
toast for a field error, one reset the typed text. A vendor's rename and default item were two undo steps.

## Decision

- **A typed answer wins** unless the year's L16 has home office days (ADR 0067). The field stays editable. Without a typed answer the payslips answer the
  question only when every month from January to December has a payslip with home office days (0 counts);
  then their sum is the value and the question counts as answered. Before that, the sum so far is the
  field's placeholder with its source ("Payslips so far: 80 through March; April missing"), and the
  question stays open, so the notes and the progress don't use a partial count. Beside a typed answer the
  source names the payslips' sum, to compare.
- Rejected: answering through the last month of a closed or past year. Closed years don't show the
  question, and a past year without its December payslip is exactly the case where the L16 value should be
  typed.
- **One way to save a field** (`src/lib/fieldSave.tsx`, `useFieldSave`): a change shows its label with Undo;
  an error for a field the form renders waits under that field, and the text stays as typed; any other
  error (also one for a field the form doesn't render) is a toast. A single field (a year question, a tax rule
  value) commits through Burrow's `useDraft` and `commitField`: a refused value stays with Rust's message and
  Escape brings the saved one back; Settings fields are Burrow's `TextField`/`NumberField`. The document, payslip, other document,
  year question and tax rule fields use it, with one shared `NoteField`. Sheets that save on a button show
  the change's Undo toast when the write is undoable. A vendor's name and default item are saved as one op.
- **Undo labels name the field**: "Change Payment Date of Pixelforge Ltd. invoice", like the payslips'.
- **Built-in rule text is versioned like a value.** Changing the text of a built-in rules file bumps its
  `ruleset` version, so open built-in years take it on at launch (0051) and years with the owner's version
  see "a newer built-in version" in Settings.

## Consequences

- A year with eleven payslips needs the L16 value typed, or the twelfth payslip, before the question counts.
- A form that adds a field with its own error slot adds its path to the list it gives `useFieldSave`;
  otherwise that error is a toast.

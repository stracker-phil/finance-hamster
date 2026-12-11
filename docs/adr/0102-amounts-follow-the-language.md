# 0102. Rust formats dates with the macOS region and amounts by the language

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `rust-formats-time-and-dates`);
reference implementation: TimeTracker ADRs 0011 and 0025.
Changed 2026-11-28: amounts follow the language; the number format setting of 0010 is gone.

## Context

Hamster shows dates and money everywhere and copies Kennzahl totals into FinanzOnline as plain numbers
(`1228,40`). Settings → Appearance once had a number format of its own beside the language, so the German
window could show `35,400.85`, which no German or Austrian reader expects.

## Decision

- Timestamps (journal, imports) are UTC milliseconds (`i64`). Bank and payment dates are calendar dates stored
  as `YYYY-MM-DD` text, never timestamps, so a tax year never shifts with the time zone.
- Rust formats dates through `NSDateFormatter` with the macOS region. The page may use `Intl` for relative
  times only.
- The language picks the number format: English `1,234.56`, German `1.234,56` (`Language::number_format`). An
  old `numberFormat` in `settings.json` is ignored.
- The copy value of a Kennzahl total is a plain number with a decimal comma and no grouping (`1228,40`). The
  tax year report stays German with a decimal comma whatever the language (ADR 0099).

- Rejected: a JS date library; hand-written formatting in the page; dates as timestamps.
- Rejected: a number format setting beside the language (0010, 2026-11-13), also switched along with the
  language: two controls for one choice.

## Consequences

- Formatting is tested in Rust; the page receives labels, not raw dates, for display.
- Typing an amount still accepts both forms.

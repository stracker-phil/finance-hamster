# 0102. Amounts follow the language

## Status

Accepted (2026-11-28). Hamster's own. Supersedes the number format setting in ADR 0010.

## Context

Settings → Appearance had a number format of its own beside the language. The German window could show
`35,400.85`, which no German or Austrian reader expects.

## Decision

- The language picks the number format: English `1,234.56`, German `1.234,56` (`Language::number_format`).
- The Number format setting is gone; an old `numberFormat` in `settings.json` is ignored.
- The tax year report stays German with a decimal comma whatever the language (ADR 0085), and the Kennzahl copy
  value stays `1228,40`.

- Rejected: Keeping the setting and switching it along with the language. Two controls for one choice.

## Consequences

- One control fewer in Settings.
- Typing an amount still accepts both forms.

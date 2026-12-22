# 0003. Errors cross the boundary as kinds

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `errors-as-kinds`); reference implementation: Taskboard ADR 0003.

## Context

The UI must react differently to a refused field, a missing record and a failed file operation, without parsing English messages.

## Decision

Every command returns `Result<T, AppError>`; `AppError` (thiserror) serializes to `{ kind, message, field? }`. The kinds are `io`, `invalid_input`, `not_found` and `internal`; a refusal of one form field carries its path in `field`, and the message says why in the UI language. The UI branches on `kind` only; `toAppError` (Burrow's `createErrorReader`) maps unknown kinds to `io`; the JSON goes through `burrow_core::error_json`. The socket and `--json` carry the same shape.

- Rejected: Matching on message text: fragile.

## Consequences

- A new failure the UI must treat specially adds a kind and a test.

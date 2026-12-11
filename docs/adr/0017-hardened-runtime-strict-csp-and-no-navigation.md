# 0017. Hardened runtime, strict CSP and no navigation

## Status

Accepted (2026-11-13). Inherited from the family catalog (app-blueprint: `hardened-runtime`); reference implementation: Taskboard ADR 0049.
Changed 2026-11-28: `style-src-elem` allows inline style elements for the notes editor (ADR 0100); it was `'self'` only.

## Context

The webview shows text from bank statements and invoices and can call commands.

## Decision

`scripts/sign-app.sh` signs with `--options runtime`; Hamster needs no entitlements (no AppleScript, no calendars). Strict CSP in `csp` and `devCsp` of `src-tauri/tauri.conf.json`: `default-src 'self'`, `script-src 'self'` (`devCsp` adds `'unsafe-inline'` for the dev server), `style-src 'self' 'unsafe-inline'`, `style-src-elem 'self' 'unsafe-inline'` in `csp` (CodeMirror mounts its styles as `<style>` elements), `img-src 'self' data:` plus the app's page scheme (`pdf-page:`), `connect-src` IPC only, `frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'`. A navigation guard (`burrow_tauri::navigation`) keeps every webview on app pages.

- Rejected: App Sandbox: breaks the CLI socket and the family tooling.
- Rejected: CSP alone.
- Rejected: `style-src-elem 'self'` only: the notes editor's styles would not load.

## Consequences

- Adding an entitlement needs its own ADR.
- Scripts stay `'self'` only in the release build; inline styles are the one relaxation.

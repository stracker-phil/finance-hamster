# Testing and dev tooling

## Commands

Coding agents don't run these themselves. They hand test writing to the `write-ts-unit-test` and
`write-rust-unit-test` agents and runs to the `ci` agent (`.claude/agents/`), so test code and test output
stay out of the main context ([`.claude/rules/testing.md`](../.claude/rules/testing.md)).

| Command | Runs |
|---|---|
| `bun run test` | Vitest UI tests (`test:ui`), then the Rust tests (`test:rust`) |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored` | the slow `#[ignore]` tests on temp folders or a temp database; the `ci` agent's integration suite |
| `bun run lint` | regenerates the IPC types and fails when `src/api/types.gen.ts` changed, then `tsc --noEmit`, `eslint .` and `cargo clippy --lib --bins -- -D warnings` (production code only) |
| `cargo fmt --manifest-path src-tauri/Cargo.toml` | Rust formatting (run before lint) |

Unit tests and lint never run at the same time: both regenerate `src/api/types.gen.ts`.

## Agents

| Agent | Does |
|---|---|
| `write-rust-unit-test` | writes Rust unit tests (`mod tests`) and integration tests; never runs them |
| `write-ts-unit-test` | writes Vitest tests next to components, mocking only `src/api`; never runs them |
| `ci` | runs one suite and replies with a pass/fail summary |
| `review-code-cleanliness` | reviews a changed file for structure, comment noise, boundaries and over-engineering |

The `ship-step` skill chains cleanup, review, `cargo fmt`, `ci`, build, launch and commit at the end of every
step.

## Rust

- **Unit tests** sit next to the code in `#[cfg(test)] mod tests`, named as behavior sentences, with exact
  and table-driven assertions.
- **Helpers** live in `src-tauri/src/test_support/`: `temp_config_dir`, builders, fakes and the demo seed,
  compiled under `cfg(any(test, feature = "test-util", debug_assertions))` (ADR 0021).
- **Contracts:** `lib.rs` tests compare `APP_NAME` and `IDENTIFIER` with both Tauri configs and
  keep the version equal in `Cargo.toml`, `tauri.conf.json` and `package.json`; each `#[ts(export)]` type has
  an `export_bindings_*` test (`bun run types`).
- **Parsers** are tested against synthetic statements in the bank's layout (`test_support/statements.rs`):
  balance check, a tampered copy, card and FX lines, a gap in the chain. Real sample statements never enter
  the repo; `HAMSTER_REAL_FIXTURES=<dir>` runs an ignored test against local copies.
- **No network:** `src-tauri/tests/no_network.rs` scans `Cargo.toml` and `cargo tree` through
  `burrow_core::no_network` for network crates other than ureq, which fetches the ECB rates (ADR 0117); it runs with the unit tests. Tests that need rates install
  `test_support/rates.rs` `FIXTURE`, never a fetch.

## Frontend

- `*.test.ts(x)` next to their code; `src/test-setup.ts` stubs `ResizeObserver`, `matchMedia` and the
  clipboard, and pretends to be a Mac (`Mod` is ⌘).
- Only `src/api` is mocked, with `createApiMock()` (`src/test/apiMock.ts`, Burrow's `mockApi` over Hamster's defaults); a test fires Rust's events through its `events` hub (Burrow's `createEventHub`); fixtures in `src/test/`.
- Testing Library queries by role or text, `userEvent` for interactions.
- Guards: `src/test/boundary.test.ts` (Tauri imports only in `api.ts` files), `src/styles/colors.test.ts`
  (no color literal outside the palettes, matching palettes), `src/styles/contrast.test.ts` (Burrow's `contrastRatio`),
  `src/styles/scrollRules.test.ts` (Burrow's `scrollRuleProblems` over every stylesheet).

## Demo data

The debug app, the tests and the README screenshots share one made-up data set in
`src-tauri/src/test_support/` (ADR 0022, [`demo-data.md`](../.claude/rules/demo-data.md)).
The debug app seeds it on its first launch with an empty data folder; `hamster dev seed --yes` (the debug
binary) starts over. Debug builds record notifications and never post them; the
demo statement and invoice PDFs are generated from invented data.

## Driving the app

The dev scripts work without stealing focus. They are macOS-only (zsh, Swift, `screencapture`, `python3`).

| Script | Does |
|---|---|
| `bun run build:app` | builds `src-tauri/target/debug/bundle/macos/Hamster (Debug).app` (`tauri.debug.conf.json`, `VITE_DEV_HOOKS=1`) |
| `scripts/dev/launch.sh [args]` | signs and restarts the debug app next to the terminal without focus; refuses a bundle older than the code |
| `scripts/dev/js.sh '<js>'` | runs JavaScript in the debug app over its socket (`@<label>` on the first line targets another window) |
| `scripts/dev/screenshot.sh <png> [--overlay]` | captures the debug window, also on another Space or under other windows (the background launch keeps the webview painting, `dev::keep_painting_when_covered`); never the release app |
| `scripts/dev/screenshot-looks.sh <dir>` | the debug window in light and dark (`light.png`, `dark.png`) for the palette review; the appearance goes back to Automatic |
| `scripts/dev/screens.sh [dir]` | the README screenshots (`docs/screens/`), dark and light, from the debug build on a fresh demo seed; the debug data folder is moved aside and restored |
| `hamster dev seed --yes` (debug binary) | quits the debug app and removes its data; the next launch seeds the demo data again |
| `scripts/dev/e2e.sh` | clicks every sidebar row and + New twice and fails when the panel, header, first sidebar row, filter field or the control moved; then opens the sample document and fails when + New, the palette or a toast leaves the native PDF preview showing |
| `scripts/stop-app.sh <path to the CLI>` | quits the release or debug app the path names and waits until it is gone; whoever launched the debug app for a check runs it when done |

## Signing

`scripts/sign-app.sh` signs with `HAMSTER_SIGN_IDENTITY`, else an Apple Development certificate, else the
`Hamster Local Signing` certificate from `scripts/create-signing-cert.sh`, else ad hoc (ADR 0019), with
the hardened runtime (ADR 0017).

# Adapting Hamster

Everything that is specific to the name, to macOS or to the owner's setup, for renaming, porting or forking.
`CLAUDE.md` points to `.claude/rules/`; the `ship-step` skill runs after every step; `.claude/agents/` hold
the subagents for tests, suites and reviews. Every new name-, path- or platform-specific place gets a row here.

## Family catalog

Hamster follows the family catalog (the `burrow` plugin's `app-blueprint` skill) and takes its shared code
from Burrow by tag (`v0.14.1`: `burrow-core` and `burrow-tauri` in `src-tauri/Cargo.toml`, `@burrow/ui` in
`package.json`; [architecture: Burrow modules](architecture.md#burrow-modules), ADR 0121). Last aligned with
the catalog: 2026-12-17. The next adoption or upgrade checks each entry of the catalog's `references/log.md`
after this date and moves the date forward when its plan is done.

## Identity

| What | Release | Debug | Where |
|---|---|---|---|
| Product name | `Hamster` | `Hamster (Debug)` | `tauri.conf.json` `productName` and window title, `tauri.debug.conf.json`, `lib.rs` `APP_NAME`, `index.html` |
| Bundle identifier | `com.philippstracker.hamster` | `com.philippstracker.hamster.debug` | both configs and `lib.rs` `IDENTIFIER` (tested); names the config dir (every profile's data and PDFs) and logs |
| Binary and CLI | `hamster` | the same, called by path | Cargo package name (also the self dev-dependency), `cli/` |
| Installed links | `~/Applications/Hamster.app`, `~/.local/bin/hamster` | never installed | `scripts/install.sh` |
| URL scheme | `finance-hamster://` | `finance-hamster-debug://` | `src-tauri/macos/links.plist` and `links-debug.plist`, `links::SCHEME` (`lib.rs` tests compare them) |
| Socket and lock | `hamster.sock`, `hamster.lock` in the config dir | its own | `lib.rs`, `instance.rs`, `scripts/dev/js.sh` |
| Config dir | `~/Library/Application Support/<identifier>/`, each profile's data in `profiles/<id>/` | its own | `lib.rs` `config_dir()`, `profiles::dir()` |
| Logs | `~/Library/Logs/<identifier>/<productName>.log`, rotated to `.1.log` … `.3.log` | its own | Tauri `app_log_dir`, `burrow_tauri::log` |
| Usage log | `usage/usage-YYYY-MM.jsonl` in the log folder, `app: "hamster"` | its own | `src-tauri/src/usage.rs` `SOURCE` (ADR 0123) |
| Signing | `HAMSTER_SIGN_IDENTITY`, else Apple Development, else `Hamster Local Signing` | same | `scripts/sign-app.sh` |
| Env vars | `HAMSTER_SIGN_IDENTITY` | adds `HAMSTER_WINDOW_FRAME`, `HAMSTER_BACKGROUND`, `HAMSTER_NOTIFICATIONS`, `HAMSTER_DEV_TERMINAL` | `src-tauri/src/dev/` `PREFIX` (Burrow's `burrow_tauri::dev` reads the first two), `scripts/dev/`; `HAMSTER_REAL_FIXTURES` in `src-tauri/tests/` |
| Dev store | — | `window.hamster` (`VITE_DEV_HOOKS=1`) | `src/main.tsx` |
| Data | the owner's | the demo seed | `src-tauri/src/test_support/` |
| UI languages | English, German (de-DE, du) | same | `settings::Language`, `src-tauri/src/i18n.rs`, `src/i18n/` (ADR 0050); a third language is a new enum value plus one text per call site and catalog key |
| Author, license | Philipp Stracker <info@philippstracker.com>, MIT | | `Cargo.toml`, `LICENSE` |

## Network hosts

| Host | What | Where |
|------|------|-------|
| `data-api.ecb.europa.eu` | the ECB reference rates, at start and while today's are missing (ADR 0117) | `src-tauri/src/rates.rs` |

Nothing else: a test checks the dependency tree for other network crates (ADR 0117). The only listener is the
CLI's Unix socket in the config dir. A new host or listener needs an ADR and a row here.

## Platform-specific code

- macOS on Apple Silicon only: the config path, Unix sockets, the overlay title bar, the Dock model,
  codesigning (`scripts/sign-app.sh`, `scripts/create-signing-cert.sh`).
- Dev scripts use zsh, Swift (`CGWindowList`) and `screencapture`.
- PDFKit through objc2 (`platform/pdf`): text extraction for statements and invoices, page rendering for
  thumbnails and the year summary PDF; the native `PDFView` over the page (`platform/pdf_view`, ADR 0057).
- `NSDateFormatter` through objc2: dates in the macOS region (ADR 0102).
- The macOS notification center (`notify/`): local reminders; UserNotifications (`platform/notifications.rs`)
  reads whether they are allowed and persistent and opens `x-apple.systempreferences:` on Hamster's page;
  `NSUserNotificationAlertStyle` in `src-tauri/macos/links*.plist` (ADR 0093).
- Every tool below runs through `burrow_core::process::Run` with a timeout (ADR 0120).
- `/usr/bin/ditto` (`platform/archive.rs`) zips a deleted profile's folder (ADR 0111).
- `/usr/bin/open` (`platform/browser.rs`) opens a rules link or a link in a subscription's notes in the browser; `tmutil`
  (`handlers.rs` `backup_included`) tells whether Time Machine backs up the data folder.

## Common changes

| Goal | Start here |
|---|---|
| A new command or shortcut | `src-tauri/src/commands/`, the menu table in `src-tauri/src/menu/`, `docs/ux.md` → Keys |
| A new setting | the `Settings` model in `src-tauri/src/settings/`, a page in `src/settings/pages/` (listed in `src/settings/pages/index.tsx`) |
| A new Tauri command | the feature's `commands.rs`, `handlers.rs`, `src/api/index.ts`, `src/test/apiMock.ts` |
| A new CLI subcommand | `src-tauri/src/cli/`, `src-tauri/src/remote/` |
| A new color | a token in every palette under `src/styles/palettes/` |
| A new bank statement layout | a new parser module beside the existing ones, its synthetic fixture, the layout id stored on each statement |
| A new tax year's Kennzahlen | add `src-tauri/resources/rules/rules-<year>.json` and list it in `taxrules::files::BUNDLED`; without a release, Settings → Tax Rules → Start <year> copies the previous year |
| A new journaled field | the op that writes it, its inverse, the History label |

## Conventions to keep

- Rust owns the logic; the page renders. IPC only in `api.ts` files; types generated with ts-rs.
- Small feature modules; split files over ~400 lines.
- No color literal outside the palettes; the native look of `ux.md`.
- Tests through public interfaces only; test code written and run by the agents.
- Debug is a separate app on demo data; nothing in the repo carries real data.
- Docs by file and symbol, never by line number; one ADR per decision, updated when it changes.

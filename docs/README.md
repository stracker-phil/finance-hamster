# Hamster technical documentation

These docs are for developers and coding agents working on the code. For what the app does and how to
use it, see the [project README](../README.md).

| Page | Covers |
|---|---|
| [architecture.md](architecture.md) | Design rules, process model, data, repository map, Burrow modules, webview hardening |
| [ux.md](ux.md) | Design language: window, tokens, type, metrics, menus, tooltips, motion, Settings, keys |
| [testing.md](testing.md) | Unit and integration tests, the test agents, the demo seed, scripts that drive the app, signing |
| [finanzonline.md](finanzonline.md) | FinanzOnline's L1 form: its tabs, headings and Kennzahlen in order, as the FinanzOnline view follows them |
| [adapting.md](adapting.md) | Family catalog and Burrow tag, identity (names, ids, paths), network hosts, platform-specific code, conventions to keep |
| [adr/](adr/README.md) | Architecture decision records: why the design is the way it is |

Pages for each layer and feature are added with the code they describe, in the same commit.

Suggested reading order: architecture, then the layer you are changing, then adapting.

The rules in [`.claude/rules/`](../.claude/rules/) are binding for changes:
- [`testing.md`](../.claude/rules/testing.md)
- [`commits.md`](../.claude/rules/commits.md)
- [`demo-data.md`](../.claude/rules/demo-data.md)
- [`stable-controls.md`](../.claude/rules/stable-controls.md)
- [`robustness.md`](../.claude/rules/robustness.md)
- [`rust-test-conventions.md`](../.claude/rules/rust-test-conventions.md)
- [`ts-test-conventions.md`](../.claude/rules/ts-test-conventions.md)

## Sibling apps and Burrow

Hamster is one app of the owner's family and shares their stack, process and look. When this repo has no
answer yet, look in the family catalog (the `burrow` plugin's `app-blueprint` skill, `../burrow`; shared code
comes from Burrow, pinned by tag): its `references/apps.md` lists the sibling apps and what each is the
reference for. Read them; never write to them.

| App | Path | Take from it |
|---|---|---|
| Taskboard | `../taskboard` | the newest decisions: scripts, ship-step, demo seed, menus, palette, motion, tooltips, Settings window, status bar, CSP and navigation guard, network gateway, rusqlite |
| Daybook | `../daybook` | the Rust command bus (`docs/commands.md`), extra windows on a native layer, menu-bar app, global shortcuts, local HTTP API, JSON stores with repair |
| TimeTracker | `../timetracker` | SQLite through sqlx, undo as ops, the seeds and showcase, performance tests, socket `watch`, the MCP server |
| DataBee | `../databee` | optional features as inline plugins, ports with fakes (`Database`, `SecretStore`), the `Secret` type |
| Launcher | `../project-launcher` | Settings search over every row, the Shortcuts page, the accent choice |
| Claude Manager | `../claude-manager` | reading folders the owner did not write, file watching, plans applied by id on files, a status bar |

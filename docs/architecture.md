# Architecture

Hamster is a private, offline Dock app that imports bank statement PDFs, sorts their lines with rules and a
short review, files invoice PDFs as ANV documents per tax year, and tracks subscriptions with a plan history.
Its moving parts are the statement parsers, the rule engine, the document store (SQLite plus PDF files), the
append-only journal, the tax-year rulesets and the reminder scheduler.

## Design rules

These rules hold everywhere in the code. Keep them when you change things.

1. **Rust owns the logic; React only renders** (ADR 0001). Validation, ordering,
   filtering, grouping, dates and the CLI are Rust. The page asks, renders and forwards intent.
2. **IPC only in `api.ts` files** (ADR 0002). Only `src/api/index.ts` (and
   `src/<module>/api.ts`) imports `@tauri-apps/*`. Everything else imports the `api` object, which is also
   what UI tests mock. `src/test/boundary.test.ts` enforces it.
3. **Errors are data** (ADR 0003). Every command returns `Result<T, AppError>`, serialized as
   `{ kind, message, field? }`. The UI branches on `kind` only.
4. **Types are generated** (ADR 0004). Every type crossing IPC derives `ts_rs::TS` and
   exports to `src/api/types.gen.ts` (camelCase). Never edit the generated file.
5. **Panics unwind** (ADR 0005). A bug fails one command, not the app. Locks are taken with the
   poison-tolerant helpers in `lock.rs`.
6. **No color literal outside `src/styles/palettes/`** (ADR 0025). A Vitest scan enforces it.
7. **The look is native and light** (ADR 0024, [ux.md](ux.md)).
8. **One write path into the data** (ADR 0007). Every change goes through the data layer's one
   write function, which validates, saves and announces it as an event. No other code writes the data.
9. **Commands live in Rust** (ADR 0008, ADR 0046). Menus, shortcuts, the palette and the CLI run
   commands of one catalog by colon id (`go:today`). A Tauri command that touches data, files or PDFs is an
   `async fn`, even without an `.await`, so it runs off the main thread and never stalls the window
   (ADR 0058).
10. **Small feature modules** (ADR 0006): by feature, pure cores, ports only where a
    swap is real, files under ~400 lines.
11. **Debug is a separate app on demo data** (ADR 0022); nothing in the repo carries
    real data ([`demo-data.md`](../.claude/rules/demo-data.md)).
12. **Local first** (ADR 0016): no network code at all; Hamster keeps no secrets.

## Process model

- One process holds the window(s); the same binary is the CLI. The first process binds `hamster.sock` and
  holds `hamster.lock` in the config dir; a second one hands its request over and exits
  (ADR 0009). A process that finds the lock taken but nobody listening waits for the lock (a holder still
  starting or quitting).
- The app works in one profile at a time (ADR 0060, ADR 0061). `profiles::open` picks it at launch and
  `profiles::switch::prepare` readies it (demo data in debug builds, built-in rules, the current tax year).
  Commands take the open profile's database once (`AppState::db`, which knows its `dir`), so a row and its PDF
  always go to the same profile. `profiles::switch::switch` opens another profile in place: the new database
  opens and `profiles.json` changes first, then `AppState::open_profile` swaps the database, the profile
  half of the settings and the notices and drops what waited in the Import and Add queues; the preview closes,
  the file check runs again and `profile_switched` makes the page drop every query and go back to Today.
- Windows are declared `visible: false` and shown by Rust, so `--hidden` never flashes them. Closing hides;
  only Quit ends the app.
- Launch requests are queued in Rust and pulled by the page (`take_launch_events`).
- No URL scheme (ADR 0047): outside callers use the CLI.
- At launch a supervised task checks every referenced PDF (exists, SHA-256 matches) and appends journal rows
  missing from `journal.jsonl`; findings become a banner, nothing is repaired silently.
- The running app tells due reminders at launch and every half hour (`app.rs` `REMINDER_INTERVAL`, ADR 0042).
- On a new local day (checked every half hour and when the window shows, `app.rs` `check_day`) the app runs `taxyears::start_on_launch`, announces what it wrote and emits `day_changed`, so views that count days follow the calendar.

## Data

Everything lives in the config dir (ADR 0012), 0700 with files 0600; each person's data in a profile folder
(ADR 0060):

```
~/Library/Application Support/com.philippstracker.hamster/
  hamster.lock, hamster.sock
  profiles.json         { active: id, profiles: [{ id, name }] } (`profiles`)
  keybindings.json      the owner's own shortcuts: { command id: accelerator | null } (`commands::keys`)
  settings.json         language, appearance, accent, number format (`settings::APP_WIDE`)
  profiles/<id>/
    hamster.sqlite      accounts, statements, transactions, rules, decisions, vendors, documents,
                        document_links, deletions, answers, entries, hidden_items, year_checks,
                        subscriptions, plans, payslips, others, tax_years, snapshots, journal
    journal.jsonl       append-only copy of the journal table, one line per changed field, never rewritten
    docs/<year>/        <yyyy-mm-dd>-<vendor>.pdf by payment date; -2, -3 on collision; evidence/ for amounts;
                        payslips/ for payslips
    docs/other/         other documents worth keeping
    docs/inbox/         undated documents under their original name
    statements/<year>/  <account>-<nr>.pdf, year of the statement's end date
    snapshots/          <year>-summary.pdf, written when a year is closed; -2, -3 after a reopen
    reminders.json      the keys of the reminders already told (ADR 0042)
    settings.json       every other setting
```

The first launch with profiles moves the data above from the config dir into the first profile
(`profiles::open`).

- **SQLite** through rusqlite (bundled), WAL, one writer and readers on blocking threads, numbered embedded
  migrations under `PRAGMA user_version`; a newer file is refused.
- **Write path** (ADR 0007, ADR 0015): every change is an `Op` with an inverse, applied by `Db::write` in one
  transaction that also writes its `journal` rows and any atomic file move of a draft document. After the
  commit the rows are appended to `journal.jsonl` and the op's events are emitted.
- **Money** is integer cents plus a currency code; foreign-currency lines also keep the original amount,
  rate and fee. Bank dates are `YYYY-MM-DD` text.
- **Statement lines** are parsed once at import, stored with the parser layout version and never re-parsed.
- **Tax rules** are built into the app (ADR 0051). Each tax year's row keeps the rules text it applies and
  whether that is the built-in version or the owner's: a year starts from its built-in rules once the calendar
  reaches it, an open built-in year takes on a newer built-in version at launch (checked, journaled), a value changed in Settings → Tax Rules makes it the owner's version, and closing the year freezes
  that text.
- **JSON stores** (`JsonStore`: atomic, 0600, defaults for missing files, unparsable files moved aside) hold
  settings, keybindings and UI state.

## Repository map

Rust (`src-tauri/src/`):

| Path | Holds |
|---|---|
| `lib.rs` | identity consts (`IDENTIFIER`, `APP_NAME`), `config_dir`, `run` (CLI or app), the config-contract tests |
| `app.rs` | the Tauri builder: plugins, window events, setup, run loop, logging |
| `cli/` | the `hamster` command line (`parse`) and how replies print (`reply`); `commands` answers without the app; `profile` changes go to the running app, and without one (or for `list`) the CLI answers from `profiles.json` (`profiles::cli`) |
| `commands/` | the catalog (ADR 0046): `COMMANDS` (colon id, title, accelerator, who runs it: the page, Settings or Rust), `run`, `list`, `shortcut_label`; page commands go to the main window as `run_command`; `handlers.rs` (the Tauri commands, Open Log Folder, Show Data Folder); `keys.rs` (the owner's shortcuts in `keybindings.json` through `JsonFile`, old dotted ids carried over, `conflict` and `reassign`; the menu bar is rebuilt and `commands_changed` sent) |
| `i18n.rs` | the UI language (ADR 0050): `lang()` (set at launch and by `update_settings`, `with_lang` per thread for tests), `tr!`/`tr_plural!` with both texts at the call site, `Text` for compile-time tables |
| `menu/` | the menu bar: macOS's standard items (texts in the UI language) around `MENUS` and `HELP` (command ids); a menu item's id is its command; rebuilt on a new language |
| `db/` | `hamster.sqlite`: `migrations.rs` (numbered, `user_version`), `change.rs` (row changes over JSON rows with inverses and field-level journal entries), `journal.rs` (the `journal` table and its `journal.jsonl` mirror: caught up from the file at launch, then each write appends after the last `seq` `Db` remembers (`append_after`, ADR 0058); `compare` finds lines edited by hand), `undo.rs`, `frozen.rs` (every change refused when its row counts in a closed tax year, ADR 0048), `Db::write`/`undo`/`redo`, `commands.rs` (`undo`, `redo`, the `data_changed` event) |
| `money.rs`, `date.rs` | cents plus currency, amount labels by the number format, the FinanzOnline copy value, typed amounts; `YYYY-MM-DD` dates and their labels: English in the region's order, German day first |
| `accounts/` | bank accounts: IBAN check and mask, the name other statements print for an account (`statement_name`, since real statements often print no counterparty IBAN), the opening and closing days statements must cover (`opened_on`, `closed_on`, ADR 0074), `add`/`edit`/`list` and their commands; changing an own account or its statement name decides the lines again in the same op |
| `payslips/` | monthly payslips and the annual one (ADR 0055, ADR 0062, ADR 0066, ADR 0067, ADR 0068): the `payslips` table (one per year and month, values optional; the L16 is month `ANNUAL` = 13, `payslips::annual`, and `payslips::monthly` leaves it out), `edit.rs` (add with or without a PDF under `docs/<year>/payslips/`, the L16 as `<year>-L16.pdf`, attach, change one value, delete; each one undoable op), `guess.rs` (the month from a "<month> <year>" at a PDF's top, the L16 from "L16" and its period's end), `check.rs` (a month against the two before, ADR 0064, a typed net too, ADR 0069; the L16 against the twelve months' sum), `bank.rs` (`Bank::load` and `Bank::check`: the payout against the credits from the 15th of its month to the 14th of the next, the employer learned from exact matches, ⚠ while no statement covers the window; ADR 0068), `view.rs` (the panel's months and the year's values, the L16's when there is one; one payslip's form, the L16's with its own hints and without net and payout, ADR 0067; an empty net or payout stands for its default, `PayslipRow::net_or_default` and `payout_or_default`, shown as the field's placeholder), `home_office` (the L16's days, which answer the year's question over everything and read-only, else the sum of the months' home office days and the months that have them; that answers in `year/page.rs` only once all twelve months have days and nothing is typed, else it is the field's placeholder; ADR 0063); amounts accept a sum such as `120.50 + 80`, `view::list` (every year with payslips or open, newest first like the other document lists: the L16 once it exists or the year is over, then December to January, a month not yet come only once it has a payslip; the filter keeps the months whose year, name or payout match; the payslip stepper follows it), `commands.rs` |
| `others/` | other documents (ADR 0056): the `others` table (title, optional date, note, a PDF under `docs/other/`), `edit.rs` (add from the Add sheet or the file panel, change title, date or note, delete; each one undoable op), `view.rs` (grouped by the year of their date), `commands.rs` |
| `taxyears/` | the `tax_years` rows (state, applied rules text), `start_on_launch` (start built-in years, then `taxrules::adopt_builtin`), `RulesSource`, `list_tax_years`, `refuse_closed` (no document change with a payment date in a closed year) |
| `taxrules/` | the tax rules (ADR 0051): `model.rs` (typed rules, unknown fields fail; `display_*` methods pick the optional `de` texts in German), `check.rs` (schema constraints and the checks before any rules are used), `files.rs` (the built-in rules, next year's copy), `diff.rs` (what edited JSON changes), `view.rs` (a year's values in plain words for Settings), `edit.rs` (change one value or the whole JSON), `import.rs` (a rules file for any year: replaces an open year's rules or starts a missing year), `overview`/`adopt_builtin`/`set_own`/`use_builtin`/`start_next`/`used_keys`, `commands.rs` (Settings → Tax Rules) |
| `../resources/rules/` | the built-in rules `rules-2025.json` and `rules-2026.json`, compiled in, with the schema and the README for editing them |
| `statements/` | bank statements: `parse/` (one parser per bank layout in `PARSERS`, reading the text layer into `ParsedStatement`; `split` finds where each statement of a batch PDF starts: `george.rs` the Sparkasse statement as Digitales Banking prints it, with no printed period, so it runs from the first to the last value date, or on its footer's day when it holds only a notice (ADR 0079); `booking.rs` a booking's card, FX and counterparty details), `check.rs` (balance and line-sum checks naming the page, the chain to the previous statement), `file_hash`; `store.rs` (the `statements` and `transactions` rows), `import.rs` (`prepare` reads and checks a PDF and refuses duplicates and unknown IBANs, `ImportQueue` holds it by token, `commit` copies it to `statements/<year>/` and stores its lines as one undoable op, tagging transfers between own accounts), `deciding.rs` (`DecisionInputs`: the rules decide an import's new lines, then the subscriptions match their charges, ADR 0041, across a batch's statements; a closed year only takes a rule's Ignore), `preview.rs` (the Import sheet for one statement: what was read, the balance and how it continues the account), `batch.rs` (a PDF of several statements: each checked and copied into a PDF of its own pages, the copy read back as the same statement (ADR 0077), already imported ones left out, all stored as one op; single files pass through to `import.rs`; ADR 0076), `view.rs` (the Accounts coverage of one year, with each account's tile, its lines to review and the total to review over every account, whatever the filter; an account is behind after the import reminder's days and shows a gap when its chain breaks), `days.rs` (the day grid, covered by `view::ranges`: a statement's days, the quiet days since the statement before it and, for a Nr. 001, the days since January 1 (ADR 0078); each day done, waiting, missing, not imported yet, still ahead or outside the account's opened and closed dates, with its line count shade; ADR 0074), `years.rs` (the years Accounts steps through: every tax year and every year with data, ADR 0059), `lines.rs` (the Account page lines with how each was decided, and which statements are missing between two groups; every account's for All transactions, ADR 0070), `line_filter.rs` (`LineFilter`: only the open lines or all, and the conditions on account, amount, date, direction, ANV item, subscription, a missing receipt and ignored lines, read from each line's `LineFacts`, ADR 0070 to ADR 0073; `AccountLines.summary` sums the listed lines while anything narrows them), `documents.rs` (the statements as documents: by account for Dokumente, one statement's facts), `commands.rs` (choose, commit, cancel, coverage, lines, statements list and view; `dropped` routes PDFs dropped on the main window: statements to `import_ready`, any other PDF to `add_ready`) |
| `platform/` | macOS frameworks: `pdf/` (PDFKit: `Pdf` text with the layout kept via `layout.rs`, which keeps touching glyphs in one word whatever the page's fonts, pages as PNG; `write.rs`, a small PDF writer with lines and shaded boxes; `metrics.rs`, the standard fonts' widths for aligning and shortening text), `pdf_view.rs` (the native `PDFView` over the page placeholder, links swallowed; a new document fits its first real frame before a pinch zoom is kept; Esc and the page's letter keys go to the webview) |
| `rules/` | line rules: `store.rs` (`rules` and `decisions` rows; a decision shares its line's id, no rule = by hand), `engine.rs` (`matches`, `decide`: first matching rule wins; `pays_own`: a line paying another own account, by IBAN or statement name), `apply.rs` (the decision changes of the rules, the subscriptions' own matching and the claims of linked invoices, ADR 0081; `settle` for the lines of one document op; never touching the owner's decisions; a closed year only takes a rule's Ignore), `mod.rs` (`save`, `delete`, `rerun`, built-ins for transfers and bank fees, items from the newest open year), `view.rs` (Settings → Rules in words), `preview.rs` (what the sheet's rule would match, before saving), `commands.rs` |
| `documents/` | invoices: `store.rs` (`documents`, `vendors`, `document_links`), `add.rs` (`prepare` refuses a hash already added, `preview` for the Add sheet, `preset` when it is opened for one bank line or one item (`document_add_choose`'s `lineId`/`itemKey`), `commit` copies to `docs/inbox/` and stores the draft, a new vendor and the link as one op; `AddQueue`), `guess.rs` (vendor, total, invoice number and date from the text), `links.rs` (linking a document to the line that paid it; `claims`: a counting invoice with an item claims its lines as ANV on that item, settled again on every link, item or state change, ADR 0081; `paying_lines`: lines the year counts through their invoice), `standing.rs` (a standing invoice's documents per tax year from one PDF: the other years, Continue into the next year (`document_continue` returns the draft to open), ADR 0082), `payments.rs` (`by_line`: the documents each line pays, shown on the Account page; the bank lines that likely paid an invoice), `amounts.rs` (work share, ANV amount keeping a refund's sign, GWG hint), `files.rs` (`relocate`: drafts move to `docs/<year>/<date>-<vendor>.pdf` after every write, as a non-undoable op of their own, never onto a file another document holds), `view.rs` (the Document page, payment first; `line_options` for the bank-line picker, the payment date's year only, ADR 0083), `depreciation_view.rs` (its Depreciation block: the yearly slices in words), `edit.rs` (`DocumentEdit`: one field of a draft per op, a new vendor created on save; a line already paying another document is refused, ADR 0049), `list.rs` (the Documents page by tax year plus Inbox, with "Is it already here?"), `vendors.rs` (Settings → Vendors: default item, rename, merge, delete when unused), `depreciation.rs` (the AfA schedule above the purchase year's GWG limit: useful life from the asset class or the document's own, half-year rule, yearly slices), `lifecycle.rs` (Finish, Unlock, Exclude, Restore; Delete from the Archive after `archive_days`, removing the file and keeping a `deletions` row; not undoable), `history.rs` (a document's History and a year's Log from the journal), `commands.rs` (add, edit, view, list, vendors; `offer` for dropped PDFs that aren't statements) |
| `year/` | the tax year page: `page.rs` (the page view, filtered by the header's text; each Kennzahl's `hidden` flag, the filing order FinanzOnline lists them in, the date a new amount starts with), `facts.rs` (what counts in the year: documents by their payments or depreciation slices, needs attention), `rows.rs` (amounts, trips and ANV lines without a document), `summary.rs` (questions, progress, the items with label, examples and Kennzahl, months with Whole year, the Pauschale note), `estimate.rs` (the rough refund estimate under the total, leaning low, from the payslips and `rates.incomeTax`, ADR 0065), `drift.rs` (a closed year's copy values from its snapshot, and "changed since closing" when the data disagrees, ADR 0048), `notes.rs` (the one worked-out note line from the estimate rules, for the FinanzOnline view), `answers.rs` (the `answers` table), `hidden.rs` (the `hidden_items` table: categories hidden while recording, carried over to a new year), `close.rs` (Close: drafts and undated documents block, missing invoices and questions warn; a `snapshots` row with the summary PDF in `snapshots/`; Reopen keeps it), `report/` (the tax year report PDF, ADR 0085: `model.rs` builds it in German from the page's calculation with every Kennzahl, the rows oldest first and receipt numbers; `layout.rs` puts it on A4 pages: cover page, Einzelaufstellung, footers), `entries.rs` (the `entries` table: amounts as typed with an evidence PDF under `docs/<year>/evidence/`, trips valued at the rules' Kilometergeld rate on their date), `evidence.rs` (`EvidenceQueue`: an evidence PDF chosen in the file panel waits under a token, which `year_entry_add` and `year_entry_attach` take, as the Import and Add queues do), `commands.rs` |
| `search.rs` | "matches elsewhere": documents and bank lines containing the filter text, for the filter field's menu and the palette |
| `filter.rs` | the filter field's matching for every list (`Filter::keeps`, `fold`): case and accents don't count, as in `src/lib/rank.ts` |
| `tile.rs` | the letter tiles of accounts and subscriptions: `TONES`, `tone` (an account's color by its place in the list), `letter` |
| `integrity/` | `verify` (every document and statement PDF against its stored hash, at launch in the background and on Verify Now; the result in `LastCheck` with the `files_checked` event), `status.rs` (Settings → Status: statement chains and balances, checksums, journal against the database line by line, inbox, tax rules; each row a value with a `Tone` and an optional `copy_text`), `commands.rs` (also `settings_show` to open Settings at a row) |
| `reminders/` | `due_today` (renewals, price changes, overdue imports, gaps, filing, the December year-end look), `tell` (each once, keys in `reminders.json` via `sent.rs`); the app runs it at launch and every half hour; `notify::Notifier::deliver` shows them in release builds (ADR 0042) |
| `today/` | the Today page: `today_view` (the next step by priority: review, invoices to attach (opening the tax year on just those), an overdue statement or else a missing one, the year's numbers, missing payslips and, once the year is over, the missing L16 (`steps::payslips_step`), drafts (one opens, several open the tax year on drafts); the next five charges, each opening its subscription, the oldest open tax year once it is over, else the current one; steps come from every open year, oldest first; how far the statements reach), `steps.rs` (one builder per kind of step), `commands.rs` |
| `subscriptions/` | subscriptions (ADR 0041): `store.rs` (`subscriptions` and `plans` rows), `matcher.rs` (`Matchers`: bank text, one charge per period, the plan's exact amount booked and another amount asked, ADR 0045; `assign` settles all lines oldest first; `plan_changed`), `schedule.rs` (next charge, cost per month), `edit.rs` (New/Edit form, Change Plan, End/Resume, Delete, refused while it has charges in a closed year; each re-matches the lines in the same op), `view.rs` (the list by next charge with the interval and reminder choices and their labels and the number of tile colors), `sheet.rs` (what the sheets start from and show while typing: the empty New form or one prefilled from a line with the default reminder and the interval from the gaps between its matching lines, the live match count with the tile letter and the start date's label, `plan_ends` for Change Plan), `detail.rs` (the detail panel; `plan_form`, what Change Plan starts from: today and the current price, or a bank line's date and charge), `commands.rs` (`subscription_new_form`, `subscription_plan_form`; End sets today) |
| `review/` | Review: `queue` (undecided lines newest first, of one account when given, with the key, suggestion and last item for it; the accounts with waiting lines and the count waiting elsewhere, ADR 0084), `plan_changed`, the active subscriptions for the Subscription choice and `actions.rs`' `action_options` (ANV, Subscription, Ignore with their names, whether Always makes a rule with them, `makes_rule`, and the message while their pick is missing, the same one `decide` refuses with; Review and the Account page's Change sheet both read them); `decide`/`decide_as` (a hand decision, optionally with an "Always do this" rule applied to the other lines in the same op; the rule matches `rule_term`: text the owner selected on the card, which must be in the line, else the title's key), `undecided_by_account` |
| `preview/` | PDFs by id (`PdfSource`, `resolve`), the `pdf_view_*` commands, `check_pdf` (`pdf_view_show` refuses a missing file or one without a `%PDF` header as NotFound), `sequence.rs` (`pdf_sequence`: every PDF of a kind in the order of the list it was opened from, from that list's own function with its filter, so stepping follows what the list showed; a document opened from a tax year steps through what `year::page` shows, carried slices included, by Kennzahl or by month) and the `pdf-page://` scheme serving page PNGs (in the CSP's `img-src`) |
| `notify.rs` | `Notifier`: records every notification; `deliver` also shows it in the notification center in release builds |
| `profiles/` | `profiles.json` and the profile folders: `open` (the first profile takes over older data), `create`, `add`, `activate`, `rename`, `named`; `cli.rs` answers `hamster profile`; `switch.rs` (`prepare`, `switch`); commands `profiles_list`, `profile_create`, `profile_switch`, `profile_rename` and the `profiles_changed` and `profile_switched` events |
| `settings/` | `settings.json`, split between the config dir (`APP_WIDE`) and the profile: language, appearance, accent, number format, original currency, own transfers, days in the Archive (`SettingsStore`, `get_settings`, `update_settings`) |
| `instance.rs`, `ipc/` | single instance: lock file, Unix socket, one JSON line per request |
| `remote/` | handles each `IpcMessage` from another process |
| `launch.rs` | launch events queued for the page (`take_launch_events`) |
| `window/` | showing and hiding windows; `settings.rs` opens Settings at a page; `navigation.rs` keeps webviews on app pages |
| `error.rs`, `events.rs`, `lock.rs`, `state.rs`, `handlers.rs` | `AppError`, event names, poison-tolerant locks, managed state, the command list |
| `store/` | `json_file.rs`: private dir creation, `write_private_file` (0600, temp + rename; every PDF the app keeps goes through it), `JsonFile` (atomic JSON files, broken ones moved aside as `.corrupt`) |
| `dev/` | debug-only hooks: window frame, background launches, `eval` |
| `test_support/` | fixtures for tests; `statements.rs` builds synthetic statements in the Digitales Banking layout (fixtures, demo data, the debug build's sample document); `demo/` seeds the debug build's made-up data on its first launch (`SEEDERS`; the demo rules decide some lines; `demo/documents.rs` adds three invented invoices; `demo/statements.rs` imports a year of statements through the real pipeline, Household missing February) and `reset` backs `hamster dev seed --yes` |
| `../tests/no_network.rs` | no network crate in `Cargo.toml` or the resolved dependency tree (ADR 0016) |

Frontend (`src/`):

| Path | Holds |
|---|---|
| `api/` | the `api` object (only place that imports `@tauri-apps/*`), `toAppError`, generated `types.gen.ts` |
| `state/` | the zustand store (route and history, where each visit keeps its filter, scroll and focused row for Back and Forward; routes are resolved so each entry names what it shows, such as the Documents tab; `leave`, the one way out of a nested page for Esc, the crumb and a delete; `replaceRoute` for a choice within a page, such as the open subscription, the tax year's view or Review's line, with `top` for one that shows other content; the Documents tab, Accounts year and Subscriptions' Ended section last shown; filter, toasts (cleared on a profile switch), confirmation; `window.hamster` in debug builds), `route.ts` (every page, `parentOf`, `sidebarKey` derived from it, `SIDEBAR_PAGES`), `useAppEvents` |
| `shell/` | `Window`, `FilesBanner` (red line while stored PDFs are missing or changed), `Sidebar` (pages, tax years, drop zone), `Header` (crumb, title, page controls, filter field with "matches elsewhere" and ⌘↩, + New), page titles, `usePageScroll` (a page's scroll and focused row for Back and Forward; the top on a new visit), `useWindowKeys` (Esc and row keys, `LEAVE_KEY` and `ROW_KEYS`; `docs/ux.md` → Keys) |
| `pages/` | each page's body (`PageBody`), the per-page header texts, `FirstRun` (no account yet), `StatementsPage` (the Accounts page: a day grid per account over one calendar year, `statements/DayGrid`, with a year stepper, ADR 0059, ADR 0074; Start Review), `AccountPage` (lines by statement with their decision, one account's or all, narrowed by `statements/filter/LineFilterBar` in the header: the open-lines toggle and the Filter popover, ADR 0070, ADR 0072), `TodayPage` (the next step as headline, quiet rows, coming up, the tax year), `ReviewPage` (one line at a time; A, S, I pick, Return confirms, J skips), `SubscriptionsPage` (by next charge, Ended folded, the detail panel; rows keep their places for the visit, `subscriptions/keptOrder.ts`), `DocumentsPage` (by year plus Inbox), `DocumentPage` (PDF beside `DocumentForm`, History on the right), `LogPage`, `ArchivePage`, `YearPage` (hero, questions, needs attention, By Kennzahl with copy buttons, By month, … menu) |
| `documents/` | `DocumentForm` (each field saves on its own), `DocumentState` (its top: the state beside Finish, Unlock… or Restore in one slot), `DepreciationBlock`, `StandingInvoice` (a standing invoice's other years and Continue into the next, asked first), `HistoryList`, `ExcludeSheet`, `DeleteSheet`, `lifecycle.ts`, `LinePicker` (link a bank line), `AddDocumentSheet` (vendor, item, the bank line that paid it, what it counts as), `addFlow.ts` (one `startAdd` behind `startAddDocument` from ⌘O, + New and the sidebar's Choose File…, `attachInvoiceTo` (the tax year's Attach PDF… for one bank line) and `addDocumentFor` (a Kennzahl's + Document): Rust's preview starts on the line or item; `useDroppedDocuments`) |
| `subscriptions/` | `flow.ts` (New, New from a line, Edit, Change Plan, End, Resume, Delete), `SubscriptionSheet` (New and Edit, with the live match count; from a line it shows `SourceLine`, whose selected text becomes the match text), `PlanSheet` (Change Plan, with the line it came from), `SubscriptionPanel` (the detail panel beside the list), `keptOrder.ts` (`place`, `merge`, `shown`: the list in the order of the visit's start, a row ended, resumed or deleted since marked in its old place) |
| `review/` | `choices.ts` (the choices a line or a "Plan changed?" card offers, named and checked from Rust's `actions`; `KEYS`, `PLAN_KEYS`, `SKIP_KEY`, which Settings → Shortcuts lists too), `decide.ts` (`decideLine`, `missingFor`, `decideError`: the one way Review and the Change sheet decide a line and show a refusal), `ReviewCard` (one line, "What is this line?" as a radio group, only the picked choice's details, and a confirm button beside one sentence of what it will do; its title and bank lines are selectable, and a selection becomes the term the Always rule or a new subscription matches, with a live "Matches N lines" count; a charge at another amount asks "Is this <subscription>?": Yes, new price · Yes, this once · No, after which it is asked like any line) |
| `year/` | `yearActions.ts` (the tax year actions the year menu and the `year:` commands share; the commands act on the year shown, else the newest), `YearSheetHost` (the Close Year and Categories sheets, opened through the store's `yearSheet`), `YearMenu` (Choose Categories…, Log, Archive, Export Tax Year…, Tax Rules… in Settings, Close Year… or Open Snapshot PDF and Reopen Year…), `CloseYearSheet`, `QuestionRow` (one of "Your year"'s questions, always editable; ADR 0063), `AddEntry` (a Kennzahl's "+ Document/Amount/Trip": the add flow with its item set, or the inline amount or trip row, dated as the page's `entryDate` says, its evidence chosen under a token), `entryActions.ts` (delete, attach and open evidence, each with an Undo toast), `PayslipPanel` (the year's sidebar: payslip sums only), `YearSidebarToggle` (its toggle in the header, before the filter field; `view:payslips`) |
| `payslips/` | `PayslipForm` (each value saves on its own), `CheckMark` (the ✓/↑/↓/⚠ beside a value, also in the year's sidebar), `AddPayslipFields` (the Add sheet's payslip side and, as `AddOtherFields`, its other side), `flow.ts` (enter, add a PDF, add an other document, toggle the year's sidebar) |
| `documents/lists/` | the tabs of Dokumente (`pages/DocumentsPage`): `InvoiceList`, `StatementList`, `PayslipList`, `OtherList`; `documents/DetailLayout` is the shared detail page (PDF over most of the page, sidebar on the right) of `DocumentPage`, `StatementPage`, `PayslipPage` and `OtherPage`; its `version` reloads the preview when a PDF is replaced under the same page (a payslip's PDF hash) |
| `statements/` | `ImportSheet` (what was read and checked; nothing is stored until Import), `importFlow.ts` (`startImport` from ⌘I, + New, the drop line and the first run; `useDroppedStatements`) |
| `accounts/` | `AccountForm` (first run and Settings) and `AccountSheet` |
| `commands/` | `pageCommands.ts` (what the main window does for each page command; an id without a handler is logged), `pageKeys.ts` (single keys a page answers to) |
| `palette/` | the ⌘K palette: commands, then the documents and bank lines the text matches |
| `queries/` | TanStack Query: the client, `useEvents` (event → stale keys, `data_changed` table → stale keys plus always `STATUS_KEY`, `day_changed` and `window_opened` → the date-based keys; one invalidation per event that restarts a refetch already running), settings, commands, accounts, tax years (`useOpenTaxYears`, the open ones newest first) and rules, statements (coverage, account lines), line rules (`lineRules.ts`), the review queue (`review.ts`), `neighbours.ts` (`usePdfSequence`, kept per visit under no list's key; `detailQuery`, the four detail pages' queries for prefetching and the header's title), `useLook` |
| `i18n/` | `en.ts` and `de.ts` (typed as the English catalog), `useT()` in components, `t()` elsewhere; `useLook` sets the language from the settings (ADR 0050) |
| `settings/`, `windows/settings/` | the Settings window: page registry and search, row controls, the pages (`RulesPage` with `RuleSheet`, `VendorsPage`, both with a search field that keeps the list's order, `matching` in `src/lib/rank.ts`); a page may have a `detail` one level down (`<page id>/<detail id>`, opened from a `DrillRow`), such as `RulesYearPage` under `TaxRulesPage` |
| `components/` | `menu/` (the one in-page menu, ADR 0030: `openMenu` puts it in the store's `menu`, `MenuHost` (once per window) draws it portaled and covers the native PDF preview while open, `PopUpButton` in place of every `<select>`, which ESLint forbids), `PdfPreview` (the placeholder the native preview follows), `Stepper` (`‹ text ›` with ←/H/P and →/L/N, `STEP_KEYS`; `YearStepper` and `documents/DocumentStepper` are built on it; `DocumentStepper` fetches `queries/neighbours`' sequence once per visit, finds the current id in it and prefetches the neighbours' detail queries), `Modal`, `ConfirmSheet`, `Toasts`, `TooltipHost`, `ErrorBoundary`, `icons.tsx` (lucide icons by role) |
| `lib/` | `fieldSave.tsx` (`useFieldSave`: every form that saves one field at a time; a change shows its Undo toast, an error for a field the form renders waits under it with the text kept, any other error is a toast; `FieldError`, the shared `NoteField`; ADR 0063), `undoToast.ts` (`undoToast`, `undoChange`, `showError`), `pdfCover.ts (overlays over the native preview, ADR 0057: a sheet hides it, menus, toasts and tooltips are cut out; `useCoversPdf`, `coversOf`, `usePdfCovers`), `theme.ts` (scheme and accent on `<html>`), `motion.ts` (`useListGlide`: rows glide to their new place; the toast stack glides from its bottom edge) |
| `styles/` | `palettes/` (every color, light and dark), accents, motion tokens, base, controls, shell, overlays, statements, rules, review, documents |
| `test/` | `createApiMock`, the module boundary test |

## Webview hardening

- CSP in `src-tauri/tauri.conf.json` (`csp` and `devCsp`): `script-src 'self'`, `style-src-elem 'self'`, no
  frames, objects, base URI or form actions, `connect-src` only to IPC (ADR 0017).
- PDFs are never embedded in the webview. The preview is a native PDFKit `PDFView` placed over a page
  placeholder by Rust (selectable text, no links, no PDF JavaScript); sheets hide it, other overlays cut holes in it (ADR 0037, ADR 0057).
  Thumbnails and the year summary are PNGs served by id through an app URI scheme (ADR 0018).
- `window/navigation.rs` keeps every webview on the app's own pages; web links go through `open_url`.
- The bundle is signed with the hardened runtime (`scripts/sign-app.sh`).

## Platform

macOS on Apple Silicon only; see [adapting.md](adapting.md) for every macOS- or name-specific place.

# Finance Hamster

My offline money archive for macOS. It hoards every invoice and bank statement so none gets lost, asks only
what it can't know, and ends each tax year with the numbers to type into the tax return.

It does three jobs:

- **Work expenses for the tax return.** In Austria, employees claim work-related costs (*Werbungskosten*) in
  their yearly return (*Arbeitnehmerveranlagung*, ANV) on the tax office's portal, FinanzOnline, one total per
  form field (*Kennzahl*). Hamster collects the invoices with the euro amount actually paid and files them by
  payment date. It spreads larger purchases over their useful life and shows one value per Kennzahl to copy.
- **Bank statements as a permanent record.** It imports the bank's PDF statements and checks their printed
  balances and numbering. It decides most lines with rules and keeps every statement as it was printed.
- **Subscriptions.** It tracks what renews when, what it costs per month, and how each price changed.

It is a local tool for one Mac, with a profile per person. Published as source, as-is: no releases, no binaries, no
support. To build it or port it, point a coding agent at [AGENTS.md](AGENTS.md).

![Today: the one next step, other open work, the next charges and the tax year so far](docs/screens/today-dark.png)

## What it does

- **Today:** the single most useful next step with one button (review new lines, attach invoices, import an
  overdue or missing statement, answer the year's numbers, finish drafts), the rest as quiet rows, the next charges
  and the tax year so far.
- **Accounts:** drop a statement PDF anywhere in the window and the account is found by its IBAN. Nothing is stored
  until the balances add up. A coverage bar per account shows each month as imported, partly imported or
  missing, and a statement that was never imported is named.
- **Review:** one line at a time, with only the question Hamster can't answer: a work expense (ANV), a
  subscription, or nothing to do. A or S or I picks, and Return confirms the sentence that says what will
  happen. Select any text on the line, such as a contract number, to make a rule that decides every such line
  from now on.
- **Subscriptions:** found in the statements by their bank text. A charge at the plan's amount is booked. A
  charge at another amount asks: a new price, a one-off, or not this subscription. A subscription takes one
  charge per period, so a second charge the next day isn't mistaken for it.
- **Invoices:** drop an invoice PDF and Hamster reads the vendor, amount and date, and finds the bank line
  that paid it. An invoice in another currency shows the ECB reference rate of its payment day and its euro amount. Finished documents are locked; deleting one needs a reason and is logged.
- **The tax year:** expenses recorded in plain categories with examples ("Computer, phone & software"), the
  home office days as one number, and a FinanzOnline view that turns them into one copy value per Kennzahl and
  works out what the tax office makes of them. The rules are built into the app for each year (kept up to date,
  changeable in Settings, frozen with a closed year).
- **Documents:** every PDF in one place, under Invoices, Statements, Payslips and Other. Each opens large
  enough to read, with its details beside it: the invoice form, a statement's balances, a payslip's numbers
  (gross, social insurance, income tax), or just a title and note for anything else worth keeping. The tax
  year's sidebar sums the payslips, and the latest payslip's home office days answer the year's question.
- **Profiles:** each person's data in a folder of its own. The switcher at the bottom of the sidebar
  opens another profile in place, or a new, empty one.
- **Keyboard first:** ⌘K finds anything and runs any command, every action has a menu item and a shortcut, and
  the `hamster` command line drives the running app.

| | |
|---|---|
| ![Review: pick what a bank line is, then confirm the sentence that says what will happen](docs/screens/review-light.png) | ![The tax year: the total to enter, what needs attention, one copy value per Kennzahl](docs/screens/year-light.png) |
| ![Subscriptions by next charge, with a subscription's plan history](docs/screens/subscriptions-dark.png) | ![Documents by tax year, with the "Is it already here?" search](docs/screens/documents-light.png) |
| ![Accounts: coverage per account over twelve months, with a missing statement named](docs/screens/accounts-dark.png) | |

All screenshots show made-up demo data from the debug build (`scripts/dev/screens.sh`).

## Privacy and persistence

- **One network request, nothing sent:** the app only fetches the ECB's euro reference rates (the request
  carries a date, nothing else); a test checks the dependency tree for any other network crate. PDF text and
  previews come from macOS's own PDFKit.
- **One folder per profile:** a profile's data is one SQLite file plus the original PDFs in
  `~/Library/Application Support/com.philippstracker.hamster/profiles/<id>/`. Original PDFs are never
  modified.
- **Nothing disappears by accident:** every change is a journaled operation, mirrored to an append-only
  `journal.jsonl`, and can be undone. Finished documents and closed tax years are locked; reopening is an
  explicit, logged act.
- **Not included:** budgeting, bookkeeping, tax calculation (beyond a rough refund estimate that leans low),
  bank connections or sync.

## Install

```sh
bun install
scripts/create-signing-cert.sh   # once per Mac, only without an Apple Development certificate
bun run tauri build && scripts/install.sh
```

This builds `Hamster.app`, links it into `~/Applications` and the `hamster` command into `~/.local/bin`. It
runs on macOS on Apple Silicon only. The statement parser reads one bank's layout (Erste Bank and Sparkasse's
"George" PDF); other banks need a parser of their own (`src-tauri/src/statements/parse/`).

## CLI

The app binary is also its command line, and talks to the running app.

| Command | Does |
|---|---|
| `hamster` | starts Hamster, or brings the running one to the front |
| `hamster --hidden` | starts without showing the window |
| `hamster status` | whether it runs, its version and its window |
| `hamster show`, `focus`, `hide`, `quit` | shows the window (`focus` also brings it to the front), hides it, quits |
| `hamster commands` | every command with its id and shortcut |
| `hamster run <command-id>` | runs a command as its menu item would, e.g. `go:statements`, `app:settings` |
| `hamster link [--markdown]` | a link to the page the window shows (`--markdown`: as `[title](url)`) |
| `hamster open <url>` | opens a `finance-hamster://` link; starts Hamster when it isn't running |
| `hamster profile [list]` | every profile; `*` marks the one Hamster opens |
| `hamster profile switch <name>` | opens that profile; a running Hamster switches to it in place |
| `hamster profile add <name> [--switch]` | adds an empty profile, and with `--switch` opens it |
| `hamster profile rename <name> <new name>` | renames a profile |
| `hamster profile delete <name>` | asks you to type the name, then removes a profile that isn't active; its folder stays as `profiles/<name>-<id>-<n>.zip` in the data folder |

`--json` prints any reply as JSON. `profile` works without the app running; profiles are named, ignoring case.

## Docs

[docs/README.md](docs/README.md) is the index of the technical documentation; [docs/adr/](docs/adr/README.md)
records why the design is the way it is.

## License

MIT, see [LICENSE](LICENSE).

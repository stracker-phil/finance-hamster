# Hamster design language

The family's shared design language (from the `app-blueprint` catalog; full token sets and CSS rules live in
Taskboard's `docs/ux.md` and `src/styles/`) plus Hamster's own window (ADR 0024).

## Hamster's window

One main window (1440×900 by default, min 1100×680) and the Settings window. No calendar, no global date,
no context filter: time appears only as tax years and statement coverage.

### Sidebar (236px, on `--window-bg`)
Top to bottom: the traffic-light strip (drags the window) · Today · Subscriptions · Accounts (count badge =
lines waiting for review) · Documents (all years) · section **Tax years**, one row per year (Open, or a lock
when closed) · the **doc zone** pinned at the bottom (drop target plus one Choose File… button; it highlights
while a PDF is dragged anywhere over the window) · footer with Settings and the profile switcher (the active profile; its menu switches, adds or renames
profiles). Rows 34px, 8px radius, 14px text;
the selected row is an accent wash with accent text.

### Header (58px, same on every page)
Title (19px bold) · one page-specific control (for example the By Kennzahl / By month switch) · the filter
field (200px, ⌘F, Esc clears; filters the current list as you type; when the text also matches elsewhere a
small menu lists those matches plus Search everywhere ⌘↩; on pages without a list it reads Search everywhere;
on Documents it and the big search field are one search)
· the **+ New** menu: Import Statement… ⌘I, Add Invoice… ⌘O, Add Payslip…, Add Other Document…, New
Subscription ⌘N. A page's trailing control (the tax year's sidebar toggle, a document's stepper) sits right
before the filter field, so the field and + New keep their place on every page.

### Pages
| Page | Shows |
|---|---|
| Today | one headline next step with one primary button (fixing notifications first while they aren't persistent, ADR 0093; then review → attach invoices → import an overdue or missing statement → the year's numbers → missing payslips → finish drafts), other open items as quiet rows, the next 5 charges from today on (a charge whose date passed counts as made, so its subscription shows its following one; "today" only on the day itself, ADR 0116), the tax year's total and progress (the oldest open year once it is over, else the current one), one line on statements; the hamster with "You're up to date" when nothing is open |
| Review | one undecided line at a time, dated with its year, of all accounts or the one chosen above the card (an account's waiting line opens Review for that account and, on a filtered list, only the lines it listed, with Show All to drop the filter; ADR 0084, ADR 0090): "What is this line?" ANV (A) · Subscription (S) · Ignore (I) picks (the suggestion starts picked), only the pick's detail, "Also decide every line containing TERM this way", one sentence of what will happen beside the confirm button (↩); Skip (J), Previous, progress bar; "Is this <subscription>?" for another amount (Yes, new price · Yes, this once · No); a done state with counts, and "Review All Accounts (N)" when only one account was done |
| Subscriptions | grouped by next charge (next 7 days · next 30 days · later, Ended collapsed); header: active count and cost per month; a detail panel with a 12-month plan timeline and the notes, their links opening in the browser; the bank text is optional: without it a subscription is a reminder only, never overdue (ADR 0118) |
| Accounts (Konten) | one day grid per account over one calendar year, a column per week, with a year stepper in the header (ADR 0075) (done in greens by line count, waiting in amber, missing and not imported yet in grays, ahead as outlines; hovering a month fades the others, clicking a day opens its lines) and a status tag per account (Up to date, N to review, Statement missing, N days behind) |
| Account | the account's lines grouped by statement, newest statement and newest line first (All transactions: every account's, from the Accounts page), narrowed by the header's open-lines toggle and the Filter popover (ADR 0073), with the count, incoming, outgoing and net total above the lines while narrowed, with a note where a statement is missing between two groups; clicking a decided line changes it in a sheet that shows the line as Review does, account and day, title, a large amount and the booking text, all selectable (ANV with its item, Subscription, Ignore; one undoable change), a waiting line opens Review, transfers are fixed; each statement's number opens its PDF |
| Tax year | recording first, filing last (ADR 0052). Hero with the total and progress ("Work costs 2026"; the FinanzOnline view says "Total to enter in FinanzOnline" with the rules version); **Your year** (number fields such as Home office days; empty = unanswered); Needs attention (missing invoices, drafts, undated scans; a bank line without its invoice has an Assign menu: Attach PDF…, give it to one of the year's open documents, Edit Bank Line…, Show Bank Line; ADR 0097); Categories / Months / FinanzOnline / Notes. Categories (default while open): each item by its plain label with examples and, where the rules give one, a link that opens in the browser (BMF Pendlerrechner ↗, ADR 0108) (categories hidden for the year, ADR 0053, or starting hidden until shown, ADR 0108, stay out unless they have an entry; "N hidden categories · Show" at the end; Show lists them below that line, so nothing above it moves), its rows (documents, amounts, trips, slices with a "From 2025" pill; row amounts only when it has several rows), its total and "+ Add" (Document, Amount or Trip); no Kennzahl and no rules text. Months: Whole year (amounts and earlier slices), then each month; a document paid in several bank lines shows each line in the month the money left, at its work share (ADR 0096). FinanzOnline (default once closed): the Werbungskostenpauschale note, then each Kennzahl with a value to enter under the L1 form's tab ("Tab 3 · Pendlerpauschale/-euro, Werbungskosten") and heading, in the form's order (ADR 0114, `docs/finanzonline.md`; unknown Kennzahlen last under "Other Kennzahlen"; Kennzahlen at 0,00 are left out, as their fields stay empty, ADR 0115; one line when nothing is to enter), its legal name, a copy button, the item's note and one worked-out line from its estimate rules ("About €928.40 counts: …"). Notes: the year's Markdown in an editor with the syntax dimmed (⌘B, ⌘I, ⌘U, ⌘L, a click ticks a todo), saved while typing; the first rule's line says "Above: export cover · Below: last pages" at its end (ADR 0103); a closed year shows the PDF its closing kept, read-only (ADR 0100); A toggle in the header before the filter field (and Tax Year → Show or Hide Payslips, ⌥⌘L) opens the year's sidebar, a full-height column on the right like a macOS inspector: the year's payslip sums and "10 of 12 payslips" with Show in Documents (ADR 0056); "Your year" stays editable and a typed answer always wins; without one, the payslips' home office days answer only once all twelve months have them, else their sum so far is the field's placeholder with "Payslips so far: 80 through March; April missing" (ADR 0063); … menu: Choose Categories…, Log, Archive, Export Tax Year… (a sheet of checkboxes: Summary, the German report PDF, always on, ADR 0099; Documents, every receipt once and the L16, ADR 0091; Other Documents, those set for the year, shown only when the year has some, ADR 0091; Notes, shown only when the year has some, ADR 0100: above the first rule (all of them without one) on the cover under a rule and "Sonstige Notizen", the rest last, ADR 0103, ADR 0105; the saved PDF then shows in Finder), Tax Rules… (Settings); Close Year… / Open Snapshot PDF |
| Document (invoice) | `DetailLayout` (ADR 0056): the PDF over most of the page; on the right the edit form (Payment → Classification with the item picker and work share → Result → Notes → More; under a foreign invoice amount the ECB reference rate of the payment or invoice day and the amount in euros at it, ADR 0117), a GWG line or the Depreciation block, and History as a disclosure; breadcrumb "Documents /" or the tax year it was opened from; at the bottom Replace PDF… (a draft only; a finished one says to unlock it first; one undoable change, ADR 0107) beside Exclude Document… |
| Payslip | `DetailLayout`: the PDF (or Attach PDF… in its place); on the right the tax year and month pickers (a move is one undoable change), "This month" (Home office days first, as on the paper among the pay lines, then Gross, Social insurance, Income tax, Net, Payout; each is the month's own value and says where on the payslip it is printed, social insurance and income tax as the sum of their running and special-payment lines, typed as `a + b`; an empty Net shows Gross − Social insurance − Income tax as its placeholder and an empty Payout shows Net, and the list and sums use those defaults; Brutto, SV and LSt carry a mark against the two payslips before (✓ same, ↑/↓ with Brutto, ⚠ not fitting Brutto; ADR 0064); the home office days show the year so far beside them, to compare with the payslip's annual sum), Replace PDF… and Delete Payslip; breadcrumb Documents |
| Statement | `DetailLayout`: the PDF; on the right its facts (account, number, period, balances, credits, debits, lines, pages, imported on), nothing editable, and Show the Lines (the account page at that statement) |
| Other document | `DetailLayout`: the PDF; on the right title, date, Tax export (Not attached or a tax year, whose export with Other Documents then includes it, ADR 0091, by date and with its note, ADR 0089) and note, Delete Document; its PDF is named by date and title |
| Documents (Dokumente) | sidebar entry; every PDF Hamster keeps (ADR 0056): the kinds Invoices · Statements · Payslips · Other as a segmented control in the toolbar beside the title (kept for the session), and a large "Is it already here?" field filtering the open kind. Invoices by tax year plus Inbox; statements by account, newest first; payslips per year with all twelve months (a missing month offers Enter and Add PDF…); other documents by the year of their date |
| Log, Archive | a tax year's journal entries; its excluded documents and the delete flow |

### Hamster-specific rules
- List rows are 44px with 14px text; amounts right-aligned in tabular figures,
  credits in the success hue, foreign amounts as muted meta beside the EUR amount.
- The detail panel (document preview, subscription details) is 520px on the right, over the list.
- A document's state heads its sidebar, beside the one step it offers in the same slot: Finish on a draft,
  Unlock… (asks first) once finished, with read-only fields, Restore once excluded. A closed year's payslip shows
  its lock note there too. Nothing appears above the PDF, so its frame never moves.
- The ANV amount is computed text with its formula as a hint, never an input. The work share is the item's
  usual use (169: 60 % for work), a switch per document; switched off, it is picked in steps of ten. Every
  view, Settings → Tax rules included, names the work share ("60 % for work"), never the private share
  (ADR 0095).
- Each Kennzahl shows one amount: its copy button shows the total like the rows under it and copies the
  FinanzOnline value (`4536,00`: decimal comma, no grouping). Rules the tax office applies only add one plain note line;
  the €132 Werbungskostenpauschale note appears only when the total is below it.
- Copy buttons put the plain number on the clipboard (`1228,40`) and confirm with a toast.
- The mascot from the app icon appears only in empty and success states.
- A missing or changed PDF shows a red banner at the top of the content until resolved; the preview of a missing or
  unreadable PDF says it can't be shown.

## Language (ADR 0050)
- English or German (Settings → Appearance). German is de-DE, addresses the owner as du, and uses macOS's
  German for standard terms (Ablage, Bearbeiten, Einstellungen …, a space before the ellipsis).
- Amounts follow the language (ADR 0102): `1,234.56` in English, `1.234,56` in German. The tax year report is
  always German.
- Bank and FinanzOnline terms stay as those sources write them in both languages (Kennzahl, Werbungskosten,
  Buchungstag); English glosses after them are dropped in German.
- Every visible text exists in both languages: `tr!` in Rust, `useT()`/`t()` in React.

## Principles
- Calm, light and native: it looks like the Mac apps beside it. The window opens at once; nothing animates
  for show.
- Fully keyboard-usable: every action is a command with a menu item, a palette entry and a rebindable
  shortcut (ADR 0033).
- One word for each thing in every label, menu item, palette title, toast and the docs (ANV, Document,
  Statement, Line, Subscription, Plan, Pool, Kennzahl, Tax year); accessible names follow the visible labels.
- Demo data in every picture.
- All configuration lives in Settings.
- A sheet asks only what it needs and shows no read-only field the owner would change later elsewhere: the
  Add document sheet has vendor, item and the paying line; the work share and the invoice amount are set on
  the Document page.

## Stable controls
- A click never changes what is under the cursor; a toggle toggles back; only closing an overlay or
  navigating away may replace what was clicked.
- Lists don't re-sort while in use; a decided or removed row keeps its place (grayed) until the page is left:
  a Review line, a subscription ended, resumed or deleted ("Ended", "Resumed", "Deleted"), a hidden tax year
  category that gets an entry.
- Controls keep their size: state shows by color and outline, never an added icon or text; buttons that only
  sometimes apply keep their slot, invisible.
- Hovering never moves anything: hover changes color only, never layout, scroll position or order.
- Push buttons show no hover. The default action is the only filled button (`.btn--primary`); a destructive
  one is red text on the plain bezel (`.btn--danger`), in sheets too, at the regular height. Quiet and icon
  buttons keep their hover tint.
- Nothing jumps, things move: fade in (CSS), glide (Burrow's `useListGlide`, which moves the toast stack inside
  Burrow's `Toasts`; no Hamster list re-sorts while open, so none glides). Hamster's variation: a disclosure (Ended
  subscriptions, hidden categories, a Kennzahl's "+ Add" row, a document's More and History) opens at once and
  its rows fade in; its height does not animate (`useHeightGlide` is not used).
- Stable in time too: a view of one entity is keyed by it; the palette keeps the previous matches while the next
  load and Return waits for them; an error leaves with the thing it was about; a selection leaves with its rows.
- One action, one run: a double click, a held key or the same action from button, key and palette writes once
  (the in-flight guard sits in the action).
- Folding into "…" follows the window width only.
- Before finishing a UI change: click every new or changed control twice and run `scripts/dev/e2e.sh`.

## Text and controls never wrap
Buttons, tabs, chips, column headers and table cells stay on one line; long text truncates with an ellipsis
and shows its full text in a tooltip. When space runs out the flexible element shrinks, never a button. Only
descriptions, bodies and empty-state text wrap.

## Type and metrics
- System font (SF Pro), SF Mono only for machine text (IBANs, file names, hashes), no bundled fonts, tabular
  figures for numbers.
- Scale 14 (list rows, body) / 13 (controls, forms) / 11–12 (meta) / 16 (section) / 19 (page title).
- 8px grid, 24px content margins. Radii: 6 (chips, tiles), 7 (pills, small buttons, menu rows), 8 (sidebar
  rows, buttons), 10–12 (groups, panels, sheets, popovers, the palette), 50% (dots).
- Traffic lights native inside the sidebar's top strip (`trafficLightPosition`); every empty strip drags the
  window.

## Tokens
Each palette (`src/styles/palettes/light.css`, `dark.css`; ADR 0025) defines every token of Burrow's contract
(`PALETTE_TOKENS`: surfaces, text, controls, lines, accent, shadows) and the hue swatches
(`--accent-hue-<hue>`, with a `-text` shade each), plus Hamster's own: pills, chips, banners, the year tiles
and the day grid states. `--app-hue` is the brown signature hue; it tints only `--sidebar-bg` and
`--settings-nav-bg` (ADR 0122). The light rule matches `:root` too, so the page has colors before the scheme is
set; both match any element with `data-scheme`, so a preview tile shows its scheme. Contrast: 4.5:1 body,
3:1 meta and large text. Accent: System or one of nine hues (ADR 0026).

The shared stylesheet `@burrow/ui/styles.css` comes after the palettes (`src/styles/index.ts`): base type,
controls (`.btn`, `.icon-btn`, `.input`, `.switch`, `.keycap`), `.segmented`, menus (`.menu`, `.menu__item`),
sheets, toasts and tooltips, all in the `burrow` cascade layer. Hamster's unlayered sheets after it win, so
`controls.css` and `overlays.css` hold only what Hamster draws differently (taller fields, bordered buttons
and key caps, the menu rows' hover), and `base.css` sets Burrow's metric tokens to Hamster's sizes: 32px
buttons (`--control-h`), 30px menu rows, sheets below the toolbar. `--px` keeps its default; the chrome does
not scale with the text size. Class names are Burrow's BEM; state is an attribute (`aria-checked`, `aria-pressed`,
`data-active`).

## Motion
Burrow's tokens: `--motion-fast` 120ms (hover, press), `--motion-base` 150ms (fades, chevrons, toggles), `--motion-slow` 200ms
(expand/collapse, popover entry), `--motion-highlight` (accent wash), `--ease-out`, `--ease-in-out`; no literal
durations elsewhere; `prefers-reduced-motion` makes movement instant and fades short (Burrow's tokens). A page
switch is instant; Review's next card fades in. Menus and popovers rise in and leave at once: Burrow's
`MenuHost` and `Popover` have no exit fade yet, and the filter field's list of matches follows the typing, so it
comes and goes at once.

## Scrollbars
None are styled; every scroll box carries Burrow's `.scroller` (`.scroller--x` sideways only, `.scroller--bare`
for a strip without a bar) and starts below its title row; no Hamster selector sets `overflow: auto` or
`scroll` (`scrollRuleProblems`). Menus and modals portal to `<body>` (ADR 0027).

## Menus (ADR 0030)
12px radius, `--border`, `--shadow-popover`, 6px padding; rows 30px, 7px radius, 13px text; optional icon,
hint or key (muted), check or ›; caps caption; hairline between groups; destructive rows in `--danger-text`.
The highlighted row is filled with the accent (`--menu-highlight`), by the mouse or the keys, also in the filter
field's list of matches elsewhere; disabled rows are muted (`--text-muted`). The bank line picker is a list of
checkboxes, not a menu: its rows tint gray. Opens at the mouse or under its button, flips, then shifts inside the
window; closes on Esc, outside press, scroll, blur, resize, a choice or a second press on its button; focus
returns to its button; ↑↓ wrapping, Home/End, ↩/Space, letters jump.
A button's menu starts on its checked row. Every menu (+ New, the tax year's …, pop-up buttons) is the one
`MenuHost` (Burrow's, wrapped in `components/MenuHost` for its name in the window's language); Burrow's
`PopUpButton` replaces `<select>` and keeps the width of its widest choice. Pickers with long
lists (bank line, vendor, subscription) get a search field.

## Tooltips (ADR 0029)
One host per window (Burrow's `TooltipHost`): it moves every `title` to `data-tooltip`, so controls write
`title`; 450ms, instant within 600ms, on focus; below or above, ≤420px, line breaks kept; ends with the current
binding.

## Overlays inside a window
Burrow's overlays: `confirm`, `Toasts` and `ErrorBoundary` through Hamster's wrappers in
`src/components/` that pass the texts (ADR 0121); `Modal`, `TooltipHost` and `Popover`, which have no texts of their own, directly. Toasts bottom right, newest on top, self-dismissing (success 2.5s,
info 4s, error 8s, with an action such as Undo 10s; the time runs only while the window shows; the same plain
message again counts up, ×3); a dismissed toast keeps its slot while the pointer is over the stack, and the stack closes up,
gliding, once it leaves. Errors read "Something went wrong" with Details, which open above the message line. Every saved change that can be undone says what changed,
with Undo; a field error waits under its field with the text kept as typed, and only an error for something
the form doesn't show becomes a toast (`useFieldSave`, ADR 0063). Sheets over `--scrim` (Import, Add document, Edit/New
subscription, Change Plan, confirms) take Esc first, trap Tab and return focus. A click beside a sheet
does nothing (only the palette closes on it; Burrow's sheets default to it), and the scrim over the toolbar still
drags the window. A sheet
grows to the window's height; a long one keeps its head and buttons and scrolls only its body. A sheet opened
from a bank line shows that line at its top. Review never decides on one click: A, S, I or a click picks, the
confirm button (or Return) beside one sentence of what will happen decides, and Undo follows. Anything that loses the
owner's data or setup (a rule, a vendor merged away) asks first in a `ConfirmSheet` that names what goes and what
stays, and Cancel and Esc keep it; deleting a document also
needs a typed reason and an "I understand this can't be undone" checkbox. The content never blanks. There is no
skeleton: the data is local, so a page draws once its first read is back. Empty states say why in few words;
Hamster's variation: they offer no button to clear a narrowing, the filter field's × and the Filter popover do.

## Command palette (ADR 0031)
⌘K; Burrow's `Palette`, placed and sized like a sheet (560px, 12px radius, below the toolbar; Hamster's
variation of the family's 640px, 16px panel) through its
`--palette-*` tokens, over `--scrim`; its rows are menu rows under the captions Commands, Documents and Bank
lines: the commands, then the documents and bank lines the text matches. ↑↓ wrap, ↩ runs (also while the
matches load: it waits for them), Esc or a click beside it closes.

## Settings (ADR 0034)
Own window in System Settings layout: 190px page list with drag strip and search (a row hit shows the page, then
the row, and opens the page scrolled to the row); page title in the strip,
an optional one-line intro; groups of rows (label and description left, control right). A row with a chevron
opens a page one level down in the same pane (System Settings' drill-down): a back button beside its title
returns, the parent page stays selected in the list. Tax Rules lists Start <next year> above the years (newest
first), each year drilling down to its values, Import JSON…, and Tax year report: the name, tax number and SV-Nummer for the exported report's cover and every page's footer (ADR 0091, ADR 0110). The current page is
filled with the accent. Pages, Finance: Rules, Vendors, Accounts, Tax Rules; App: Reminders, Privacy & Data,
Appearance, Shortcuts, Status, About. The search finds every row. Status values copy on click ("Copied
<label>"); only ok, warning and error carry an icon, and a clipboard icon takes its place on hover or focus.
Hamster's variations: group headings sit 2px in, and the window keeps its colors with another window in front (no
`window-blurred` graying). About shows the name above Version, Purpose, the data folder (Show in Finder) and the log folder (Open);
it and the Appearance rows are Burrow's default blocks. Fields commit on leaving them or on Return; a value
Rust refuses stays with its message below, Escape brings the saved value back. Shortcuts groups rows by where
the key works ("In every window", then each page's fixed keys) under one filter that keeps their order; a
recorder with Reset and Remove icons in fixed slots; the menu's keys rest while a key is recorded; it asks
before taking a key another command holds (Reassign).

## Keys
App actions are Rust commands with colon ids (ADR 0046); page keys (Review's A, S, I, J) are fixed, printed on their buttons and never fire in text fields. They are Burrow page commands with a fixed `defaultBinding`, offered while their page shows (`usePageKeys`) and run by Burrow's page keys under `keyVerdict`; Review's keys lie in the `review` scope, so its J wins over the window's. The menu bar's commands are page commands too, without a key: Rust's menu holds their bindings. Settings → Shortcuts lists every fixed key from the code that answers it (`review/choices.ts`, `components/Stepper`, `shell/useWindowKeys`, `commands/pageKeys`), labelled by Burrow's `chordLabel`, so the list can't fall behind; its filter keeps their order (Burrow's `matching`). Menus in Mac order; Edit ends with Copy Link to This Page (⌥⌘C, ADR 0087); File holds Import Statement, Add Invoice, Add Payslip, Add Other Document and New Subscription; Edit also holds Filter This Page (⌘F); View holds the window's appearance only (Enter Full Screen); Go holds the Command Palette (⌘K), the sidebar's pages (⌘1–⌘4), Review Lines and
its tax years, newest first (⌘5–⌘9); Tax Year holds the year menu's commands (Export Tax Year ⌘E, Choose Categories, Tax Rules, Show or Hide Payslips ⌥⌘L, Log, Archive, Open Snapshot PDF, Close and Reopen), which act on the tax year shown, else the newest one, and say so when the year's state doesn't allow them; Help holds Open Log Folder and Show Data Folder. Plain letters stay off menu items; a key of the owner's that a
menu item cannot carry shows after its label (Burrow's menu plan). One binding per command.

Every way to do one thing runs the same function, so a click, a key, a menu item and the palette have the same
effect: the menu bar, the palette, the CLI, the + New menu and the sidebar's pages run the command by id
(Burrow's `runPageCommand`); a key only calls what the matching control calls. Return and Space on a focused button
press that button, never a page key. While a sheet, a menu or the palette is open (Burrow's `overlayTakesKeys`), page
keys and every command Rust sends wait, so nothing acts behind the cover; only undo and redo still edit a focused
text field. The + New menu runs its rows `fromOverlay`.

Navigation never loses the place. Every history entry names exactly what it shows: a sidebar row or Go command
fills in the Documents tab and Accounts year shown last, and the current year page's view, so clicking the row of the
page already shown does nothing. A choice within a page replaces the route instead of adding a Back step and keeps
the filter (`replaceRoute`): the open subscription (also when reached from the sidebar or the palette), the Documents
tab and the Accounts year (those two start at the top; the search stays, so "Is it already here?" asks every kind),
the tax year's view and Review's current line. Back, Forward and Esc bring back the filter, the scroll and the
focused row (each `data-row` names its row); a one-shot scroll on arrival (an account's statement, a tax year's
attention focus) stays out of their way. Subscriptions' Ended section stays open for the session and opens for a
selected ended subscription. Review's done state leaves in place of the empty Review.

Window keys, fixed like page keys and never in text fields:
- **Esc** leaves a nested page (a document, payslip, statement, account, Review, Log, Archive) exactly like the
  header's crumb: both run the store's `leave`, which goes back to the page it was opened from, with that page's
  filter and scroll, else to the page it belongs to (`parentOf` in `state/route.ts`). The crumb names that page.
  In a field, the field's own Esc goes first (the filter field clears its text); then Esc leaves the field
  (`useWindowKeys`), and the page's Esc commands skip text fields. The native PDF preview passes Esc and the page's letter keys (H J K L N P,
  without a modifier) on to the page; the arrows stay with the PDF. After a delete, the page
  leaves the same way and drops out of the history.
- **⌥1–⌥9** pick that option of the page's main switch (`useOptionDigits` beside Burrow's `SegmentedControl`:
  Documents' tabs, the tax year's views), through the same `onChange` as a click. Their tooltips name the key
  (`optionKeyTitles`).
- **↓/J** and **↑/K** walk the rows of the page's list (buttons marked `data-row`); the first press takes the first
  row in view, so the list keeps its place. Return opens the focused row.
- **←/H/P** and **→/L/N** step to the previous or next item of the page's stepper (`components/Stepper`): the year on
  Accounts and on a tax year page, the document on a document's page (invoice, statement, payslip, other).

A document's page has `‹ 3 of 12 ›` before the filter field: it steps through the list it was opened from, in that
list's order and with that list's filter (a document opened from a tax year: the documents that year's page shows,
Needs attention first, then its Categories or Months rows, carried slices included; opened from elsewhere, its
Documents tab unfiltered), in place, so Esc and the crumb still return to that list. The list is read once on
entering and kept while stepping: a document edited meanwhile (a new pay date, another year) keeps its place. The
stepper shows from the start, its arrows disabled until the list is known; the neighbours' pages load ahead.

## Palette checks
`src/styles/colors.test.ts` keeps literals inside `src/styles/palettes/`, the two palettes' token sets
equal and the contract complete; `src/styles/contrast.test.ts` enforces 4.5:1 for body text and 3:1 for meta and large text;
`scripts/dev/screenshot-looks.sh` captures the debug window in light and dark for review.

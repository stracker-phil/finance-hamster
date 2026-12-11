# Architecture decision records

Why Hamster is built the way it is. One record per decision, in Nygard format, at most one page.

- One record per decision, always the current one. When a decision changes or gains an exception, update its
  record: the old choice moves to Rejected with the reason it was left, and Status gains a dated line saying
  what changed. The number stays; the title follows the decision. A new record is only for a new topic.
  Records written before this rule keep their "Superseded by NNNN" lines.
- Status is dated. The Decision names the alternatives it rejected.
- Records taken from the family catalog (the `burrow` plugin's `app-blueprint` skill) say so under Status, with the slug;
  they state the decision as it holds for Hamster.

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-rust-owns-the-logic.md) | Rust owns the logic; React only renders | Accepted (2026-11-13) |
| [0002](0002-ipc-in-api-files.md) | IPC only in api.ts files | Accepted (2026-11-13) |
| [0003](0003-errors-as-kinds.md) | Errors cross the boundary as kinds | Accepted (2026-11-13) |
| [0004](0004-generated-ipc-types.md) | IPC types are generated with ts-rs | Accepted (2026-11-13) |
| [0005](0005-panics-unwind.md) | Panics unwind | Accepted (2026-11-13) |
| [0006](0006-small-feature-modules.md) | Small feature modules | Accepted (2026-11-13) |
| [0007](0007-one-write-path.md) | One write path, mirrored to an append-only journal | Accepted (2026-11-13) |
| [0008](0008-commands-in-rust.md) | Commands live in a Rust bus | Accepted (2026-11-13); bus, page-key and links clauses superseded by 0046, 0047 |
| [0009](0009-cli-asks-the-running-app.md) | The CLI asks the running app | Accepted (2026-11-13) |
| [0010](0010-rust-formats-dates-and-amounts.md) | Rust formats dates and amounts with the macOS region | Accepted (2026-11-13) |
| [0011](0011-sibling-apps-talk-through-the-cli.md) | Sibling apps talk through the CLI | Accepted (2026-11-13) |
| [0012](0012-one-sqlite-file-through-rusqlite.md) | One SQLite file through rusqlite, PDFs as plain files beside it | Accepted (2026-11-13) |
| [0013](0013-json-stores-repair-on-load.md) | JSON stores repair themselves on load | Accepted (2026-11-13) |
| [0014](0014-reads-go-through-tanstack-query.md) | Reads go through TanStack Query | Accepted (2026-11-13) |
| [0015](0015-undo-runs-ops-with-inverses.md) | Undo runs ops with inverses | Accepted (2026-11-13) |
| [0016](0016-no-network.md) | No network | Accepted (2026-11-13); superseded in part by 0117 |
| [0017](0017-hardened-runtime-strict-csp-and-no-navigation.md) | Hardened runtime, strict CSP and no navigation | Accepted (2026-11-13) |
| [0018](0018-pdfs-and-bank-text-are-untrusted.md) | PDFs and bank text are untrusted content | Accepted (2026-11-13); preview superseded by 0037 |
| [0019](0019-signing.md) | Builds are signed with an Apple Development certificate | Accepted (2026-11-13) |
| [0020](0020-every-release-gets-a-new-version.md) | Every release build gets a new version | Accepted (2026-11-13) |
| [0021](0021-test-doubles-behind-test-util.md) | Test doubles live behind test-util | Accepted (2026-11-13) |
| [0022](0022-debug-build-on-demo-data.md) | The debug build is a separate app on demo data | Accepted (2026-11-13); scheme clause superseded by 0047 |
| [0023](0023-debug-hooks.md) | Debug hooks drive the app without focus | Accepted (2026-11-13) |
| [0024](0024-native-look-following-the-mockup.md) | The native look, with the main window following the mockup | Accepted (2026-11-13) |
| [0025](0025-color-palettes.md) | Every color is a palette token | Accepted (2026-11-13) |
| [0026](0026-automatic-light-or-dark-plus-an-accent.md) | Automatic, Light or Dark with one palette each, plus an accent | Accepted (2026-11-13) |
| [0027](0027-overlay-scrollbars.md) | Overlay scrollbars only | Accepted (2026-11-13) |
| [0028](0028-motion-and-stable-controls.md) | Motion tokens and stable controls | Accepted (2026-11-13) |
| [0029](0029-tooltip-host.md) | One tooltip host per window | Accepted (2026-11-13) |
| [0030](0030-menus-are-drawn-in-the-page.md) | Menus are drawn in the page | Accepted (2026-11-13) |
| [0031](0031-the-palette-runs-the-menus.md) | The palette runs the menus | Accepted (2026-11-13) |
| [0032](0032-the-menu-bar-is-updated-in-place.md) | The menu bar is updated in place | Accepted (2026-11-13) |
| [0033](0033-keyboard-first.md) | Keyboard first | Accepted (2026-11-13) |
| [0034](0034-settings-window.md) | Settings is a window of its own | Accepted (2026-11-13) |
| [0035](0035-closing-the-window-keeps-the-app-running.md) | Closing the window keeps the app running in the Dock | Accepted (2026-11-13); reminder clause superseded by 0042 |
| [0036](0036-no-status-bar.md) | No status bar | Accepted (2026-11-13) |
| [0037](0037-pdfs-show-in-a-native-pdfview.md) | PDFs show in a native PDFView over the page | Accepted (2026-11-13); overlay handling superseded by 0057 |
| [0038](0038-tax-rules-are-versioned-data-per-year.md) | Tax rules are versioned data per year, split into copy values and preview | Superseded by 0040 |
| [0039](0039-werbungskosten-only-open-for-other-l1-sections.md) | Werbungskosten only, open for other L1 sections | Accepted (2026-11-13); partly superseded by 0040 |
| [0040](0040-tax-rules-live-in-a-json-file-per-year.md) | Tax rules live in a JSON file per year; the tax year shows one copy value per Kennzahl | Accepted (2026-11-13); file handling superseded by 0051 |
| [0041](0041-subscriptions-match-their-own-charges.md) | Subscriptions match their own charges, by plan period | Accepted (2026-11-13); tolerance superseded by 0045 |
| [0042](0042-reminders-are-told-by-the-running-app.md) | Reminders are told by the running app | Accepted (2026-11-13) |
| [0043](0043-the-year-check-stores-only-its-date.md) | The year check asks from the ruleset and stores only its date | Superseded by 0052 |
| [0044](0044-subscription-tolerance-is-a-percentage.md) | A subscription's amount tolerance is a percentage | Accepted (2026-11-14); superseded by 0045 |
| [0045](0045-subscriptions-ask-about-another-amount.md) | Subscriptions ask about another amount and take one charge per period | Accepted (2026-11-14) |
| [0046](0046-commands-are-a-catalog-with-colon-ids.md) | Commands are a catalog with colon ids; page keys are fixed | Accepted (2026-11-15) |
| [0047](0047-no-links.md) | No links | Accepted (2026-11-15); superseded by 0087 |
| [0048](0048-closed-years-are-frozen-in-the-write-path.md) | Closed years are frozen in the write path and show what was filed | Accepted (2026-11-15) |
| [0049](0049-refunds-net-against-charges.md) | Refunds net against charges; one line pays one document | Accepted (2026-11-15) |
| [0050](0050-german-as-a-second-ui-language.md) | German as a second UI language | Accepted (2026-11-15) |
| [0051](0051-tax-rules-are-built-in-and-edited-in-the-app.md) | Tax rules are built into the app and edited in the app | Accepted (2026-11-15) |
| [0052](0052-record-in-plain-words-file-in-finanzonline-terms.md) | Record in plain words, file in FinanzOnline terms; no year check | Accepted (2026-11-15) |
| [0053](0053-hide-unused-categories-per-year.md) | Hide unused categories per year; FinanzOnline lists every Kennzahl | Accepted (2026-11-15) |
| [0054](0054-import-a-rules-file-for-any-year.md) | Import a rules file for any year | Accepted (2026-11-15) |
| [0055](0055-payslips-as-their-own-record.md) | Payslips as their own record; home office days from the latest one | Accepted (2026-11-15); where payslips show changed by 0056; home office days superseded by 0062; home office answer superseded by 0063 |
| [0056](0056-dokumente-holds-every-pdf.md) | Dokumente holds every PDF; one detail layout; a real tax-year sidebar | Accepted (2026-11-15) |
| [0057](0057-overlays-cut-holes-in-the-pdf-preview.md) | Overlays cut holes in the PDF preview instead of hiding it | Accepted (2026-11-16) |
| [0058](0058-commands-run-off-the-main-thread.md) | Data commands run off the main thread | Accepted (2026-11-16) |
| [0059](0059-accounts-show-one-calendar-year.md) | Accounts show one calendar year, stepped in the toolbar | Accepted (2026-11-16); month pills superseded by 0074 |
| [0060](0060-one-folder-per-profile.md) | One folder per profile; switching starts the app anew | Accepted (2026-11-16); restart superseded by 0061 |
| [0061](0061-switch-profiles-in-place.md) | Switch profiles in place | Accepted (2026-11-16) |
| [0062](0062-payslip-values-per-month.md) | Every payslip value is the month's own | Accepted (2026-11-18); home office answer superseded by 0063 |
| [0063](0063-typed-answers-win-and-one-way-to-save-a-field.md) | A typed answer wins; one way to save a field | Accepted (2026-11-18); home office answer superseded by 0066 while an L16 has days |
| [0064](0064-payslip-amounts-checked-against-earlier-months.md) | Payslip amounts checked against the months before | Accepted (2026-11-18) |
| [0065](0065-a-rough-refund-estimate.md) | A rough refund estimate, leaning low | Accepted (2026-11-19) |
| [0066](0066-the-annual-payslip-gives-the-years-values.md) | The annual payslip (L16) gives the year's values | Accepted (2026-11-19); "same fields" superseded by 0067 |
| [0067](0067-the-annual-payslip-has-no-net-or-payout.md) | The annual payslip (L16) has no net or payout | Accepted (2026-11-19) |
| [0068](0068-the-payout-is-checked-against-the-bank.md) | The payout is checked against the bank statements | Accepted (2026-11-19) |
| [0069](0069-a-typed-net-is-checked-like-the-income-tax.md) | A typed net is checked like the income tax | Accepted (2026-11-19) |
| [0070](0070-the-account-page-filters-its-lines.md) | The Account page filters its lines | Accepted (2026-11-19); Description condition superseded by 0071, show control by 0072 |
| [0071](0071-the-filtered-lines-are-summed.md) | The filtered lines are summed; descriptions stay in the header field | Accepted (2026-11-19) |
| [0072](0072-yes-no-filters-and-one-open-toggle.md) | More line conditions, and one toggle for the open lines | Accepted (2026-11-19); "Counts as" superseded by 0073 |
| [0073](0073-anv-item-and-subscription-are-separate-conditions.md) | ANV item and subscription are separate conditions | Accepted (2026-11-19) |
| [0074](0074-accounts-show-each-day.md) | Accounts show each day of the year | Accepted (2026-11-19); blue superseded by 0075 |
| [0075](0075-waiting-days-are-amber.md) | Waiting days are amber | Accepted (2026-11-19) |
| [0076](0076-batch-statements-split-into-one-pdf-each.md) | Batch statements split into one PDF each | Accepted (2026-11-19); copy check superseded by 0077 |
| [0077](0077-a-batch-copy-is-checked-as-a-statement.md) | A batch copy is checked as a statement | Accepted (2026-11-19) |
| [0078](0078-nr-001-covers-from-january-1.md) | Nr. 001 covers from January 1 | Accepted (2026-11-19) |
| [0079](0079-a-notice-statement-runs-on-its-footer-day.md) | A notice statement runs on its footer's day | Accepted (2026-11-19) |
| [0080](0080-linking-an-invoice-decides-its-line.md) | Linking an invoice decides its line | Accepted (2026-11-19); keeping the decision superseded by 0081 |
| [0081](0081-a-counting-invoice-owns-its-lines-decision.md) | A counting invoice owns its line's decision | Accepted (2026-11-20) |
| [0082](0082-a-standing-invoice-has-a-document-per-year.md) | A standing invoice has a document per tax year | Accepted (2026-11-20) |
| [0083](0083-the-line-picker-offers-the-documents-year.md) | The line picker offers the document's year | Accepted (2026-11-20) |
| [0084](0084-review-can-be-narrowed-to-one-account.md) | Review can be narrowed to one account | Accepted (2026-11-20) |
| [0085](0085-the-tax-year-report-is-german-and-lists-every-kennzahl.md) | The tax year report is German and lists every Kennzahl | Accepted (2026-11-20); number format and cover superseded by 0088 |
| [0086](0086-the-tax-year-bundle-holds-every-receipt-once.md) | The tax year bundle holds every receipt once | Accepted (2026-11-20); groups chosen separately by 0091 |
| [0087](0087-links-open-pages-and-never-change-anything.md) | Links open pages and never change anything | Accepted (2026-11-20) |
| [0088](0088-the-report-is-headed-as-the-arbeitnehmerveranlagung.md) | The report is headed as the Arbeitnehmerveranlagung | Accepted (2026-11-20) |
| [0089](0089-other-documents-are-named-by-date-and-title-and-carry-their-note.md) | Other documents are named by date and title and carry their note into the bundle | Accepted (2026-11-21) |
| [0090](0090-lines-before-the-first-tax-year-stay-out-of-the-lists.md) | Lines before the first tax year stay out of the lists | Accepted (2026-11-24) |
| [0091](0091-the-export-picks-receipts-and-other-documents-separately.md) | The export picks receipts and other documents separately | Accepted (2026-11-24) |
| [0092](0092-the-previous-month-is-reminded-until-it-is-done.md) | The previous month is reminded until it is done | Accepted (2026-11-28) |
| [0093](0093-notifications-must-be-persistent.md) | Notifications must be persistent, and Hamster checks it | Accepted (2026-11-28) |
| [0094](0094-the-work-share-is-the-usual-use-or-a-picked-share.md) | The work share is the item's usual use or a picked share | Accepted (2026-11-28); Tax rules amended by 0095 |
| [0095](0095-tax-rules-show-the-work-share.md) | Tax rules show the work share | Accepted (2026-11-28) |
| [0096](0096-months-follow-the-money.md) | The Months view follows the money | Accepted (2026-11-28) |
| [0097](0097-a-bank-line-without-its-invoice-offers-every-fix.md) | A bank line without its invoice offers every fix in one menu | Accepted (2026-11-28) |
| [0098](0098-a-bundled-documents-note-is-framed-under-its-stamp.md) | A bundled document's note is framed under its stamp | Accepted (2026-11-28) |
| [0099](0099-the-report-cover-states-only-what-to-enter.md) | The report's cover states only what to enter; one table lists rows and documents | Accepted (2026-11-28) |
| [0100](0100-a-tax-year-keeps-notes.md) | A tax year keeps notes, archived as a PDF when it closes | Accepted (2026-11-28) |
| [0101](0101-every-page-of-a-bundled-document-is-stamped.md) | Every page of a bundled document is stamped | Accepted (2026-11-28) |
| [0102](0102-amounts-follow-the-language.md) | Amounts follow the language | Accepted (2026-11-28) |
| [0103](0103-notes-above-the-first-rule-go-on-the-export-cover.md) | Notes above the first rule go on the export's cover | Accepted (2026-12-03) |
| [0104](0104-notes-tables-print-across-the-full-width.md) | Tables in the notes print across the full width | Accepted (2026-12-03) |
| [0105](0105-the-covers-notes-get-a-title-and-tables-share-one-look.md) | The cover's notes get a title, and both tables share one look | Accepted (2026-12-03) |
| [0106](0106-every-exported-page-names-the-owner-and-its-place.md) | Every exported page names the owner and its place in the PDF | Accepted (2026-12-03), partly superseded by 0110 |
| [0107](0107-a-draft-can-replace-its-pdf.md) | A draft can replace its PDF | Accepted (2026-12-03) |
| [0108](0108-categories-start-hidden-and-commuting-counts-in-the-estimate.md) | Categories start hidden per profile; commuting counts in the estimate | Accepted (2026-12-03) |
| [0109](0109-a-profile-can-go-without-transactions.md) | A profile can go without transactions | Accepted (2026-12-03) |
| [0110](0110-bundled-documents-carry-the-mark-in-their-page.md) | Bundled documents carry the page mark in their page | Accepted (2026-12-03) |
| [0111](0111-a-deleted-profile-stays-as-a-zip.md) | A deleted profile stays as a zip | Accepted (2026-12-03) |
| [0112](0112-a-profile-can-skip-the-home-office-question.md) | A profile can skip the home office question | Accepted (2026-12-03) |
| [0113](0113-the-subscriptions-page-opens-with-an-overview.md) | The Subscriptions page opens with an overview | Accepted (2026-12-03) |
| [0114](0114-the-finanzonline-view-follows-the-l1-form.md) | The FinanzOnline view follows the L1 form | Accepted (2026-12-04) |
| [0115](0115-kennzahlen-without-an-amount-are-not-listed-for-filing.md) | Kennzahlen without an amount are not listed for filing | Accepted (2026-12-04) |
| [0116](0116-coming-up-lists-only-charges-ahead.md) | Coming up lists only charges ahead | Accepted (2026-12-04) |
| [0117](0117-fetched-ecb-reference-rates.md) | Fetched ECB reference rates | Accepted (2026-12-04) |
| [0118](0118-subscriptions-without-bank-text-and-with-notes.md) | Subscriptions without bank text, and with notes | Accepted (2026-12-10) |
| [0119](0119-logs-carry-no-content.md) | Logs carry no content | Accepted (2026-12-11) |
| [0120](0120-tools-run-through-one-helper.md) | Tools run through one helper | Accepted (2026-12-11) |

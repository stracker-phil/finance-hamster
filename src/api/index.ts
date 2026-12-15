import { getName, getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { UsageEvent, UsageVia } from "@burrow/ui";
import type { CategoryChoice, Account, AccountEdit, AccountLines, LineFilter, Action, Elsewhere, YearPage, NewEntry, TodayView, RulePreview, FileCheck, LastFileCheck, StatusGroup, CloseCheck, SubscriptionsView, SubscriptionDetail, SubscriptionForm, PlanForm, MatchCount, AddInput, AddPreview, ArchivedDocument, DeletionView, Continued, DocumentEdit, DocumentGroup, DocumentStep, DocumentView, HistoryEntry, VendorChange, VendorsView, Estimate, EvidenceChoice, LineChoice, Coverage, ReviewQueue, RuleForm, RulesView, Covers, Frame, ImportPreview, PdfSource, SourceKind, Target, AppError, AppInfo, CommandInfo, ErrorKind, EventName, EventPayloads, JsonPreview, NewAccount, AccountStatements, BundleContents, BundleParts, HereLink, Place, OtherEdit, OtherGroup, OtherView, StatementView, PayslipAdded, PayslipEdit, PayslipView, PayslipsYear, RulesImport, RulesOverview, RulesYearView, OpenDocument, Permission, Profiles, Settings, SettingsPatch, TaxYear, YearNotes, LineDetails } from "./types";

export * from "./types";

/** The app's IPC entry point (ADR 0002). Tests mock this module. */
export const api = {
  launchListen: () => invoke<void>("launch_listen"),
  linkHere: (place: Place, filter: string, title: string) => invoke<void>("link_here", { place, filter, title }),
  linkCurrent: () => invoke<HereLink | null>("link_current"),
  /** Writes a page error (a crash, an e2e result) to the app's log. */
  logFrontendError: (message: string) => invoke<void>("log_frontend_error", { message }),
  appInfo: async (): Promise<AppInfo> => {
    const [name, version] = await Promise.all([getName(), getVersion()]);
    return { name, version };
  },
  listCommands: () => invoke<CommandInfo[]>("list_commands"),
  /** Runs a command by id; `via` is where the owner started it, for the usage log. */
  runCommand: (id: string, via: UsageVia = "button") => invoke<void>("run_command", { id, via }),
  usageRecord: (event: UsageEvent) => invoke<void>("usage_record", { event }),
  /** Gives a command its own shortcut (`CmdOrCtrl+Shift+K`), or none with null. */
  keybindingSet: (id: string, accelerator: string | null) => invoke<void>("keybinding_set", { id, accelerator }),
  keybindingReset: (id: string) => invoke<void>("keybinding_reset", { id }),
  /** Refuses a shortcut the command can never have, with the reason as the error. */
  keybindingCheck: (id: string, accelerator: string) => invoke<void>("keybinding_check", { id, accelerator }),
  keybindingReassign: (id: string, accelerator: string) => invoke<void>("keybinding_reassign", { id, accelerator }),
  /** Rests the menu bar's keys while Settings records a shortcut. */
  menuKeysPause: (paused: boolean) => invoke<void>("menu_keys_pause", { paused }),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch: SettingsPatch) => invoke<Settings>("update_settings", { patch }),
  showDataFolder: () => invoke<void>("show_data_folder"),
  /** What macOS allows Hamster's notifications, as last read. */
  notificationPermission: () => invoke<Permission>("notification_permission"),
  /** macOS's question when it never asked, then Hamster's page in System Settings → Notifications. */
  fixNotifications: () => invoke<void>("fix_notifications"),
  dataFolder: () => invoke<string>("data_folder"),
  profilesList: () => invoke<Profiles>("profiles_list"),
  /** Makes an empty profile and starts the app anew on it. */
  profileCreate: (name: string) => invoke<void>("profile_create", { name }),
  /** Starts the app anew on another profile. */
  profileSwitch: (id: string) => invoke<void>("profile_switch", { id }),
  profileRename: (id: string, name: string) => invoke<void>("profile_rename", { id, name }),
  /** The label of what was undone, or null when there was nothing. */
  undo: () => invoke<string | null>("undo"),
  redo: () => invoke<string | null>("redo"),
  listAccounts: () => invoke<Account[]>("list_accounts"),
  addAccount: (account: NewAccount) => invoke<Account>("add_account", { account }),
  editAccount: (id: string, account: AccountEdit) => invoke<void>("edit_account", { id, account }),
  listTaxYears: () => invoke<TaxYear[]>("list_tax_years"),
  rulesOverview: () => invoke<RulesOverview>("rules_overview"),
  rulesYear: (year: number) => invoke<RulesYearView>("rules_year", { year }),
  /** Each returns the label of its change. */
  rulesSetValue: (year: number, path: string, value: string) => invoke<string>("rules_set_value", { year, path, value }),
  rulesJson: (year: number) => invoke<string>("rules_json", { year }),
  rulesPreviewJson: (year: number, text: string) => invoke<JsonPreview>("rules_preview_json", { year, text }),
  rulesSetJson: (year: number, text: string) => invoke<string>("rules_set_json", { year, text }),
  rulesUseBuiltin: (year: number) => invoke<string>("rules_use_builtin", { year }),
  rulesStartNext: () => invoke<string>("rules_start_next"),
  rulesImportChoose: () => invoke<RulesImport | null>("rules_import_choose"),
  rulesImport: (text: string) => invoke<string>("rules_import", { text }),
  payslipsYear: (year: number) => invoke<PayslipsYear>("payslips_year", { year }),
  payslipsList: (query: string) => invoke<PayslipsYear[]>("payslips_list", { query }),
  statementsList: (query: string) => invoke<AccountStatements[]>("statements_list", { query }),
  statementView: (id: string) => invoke<StatementView>("statement_view", { id }),
  othersList: (query: string) => invoke<OtherGroup[]>("others_list", { query }),
  otherView: (id: string) => invoke<OtherView>("other_view", { id }),
  otherAddWaiting: (token: string) => invoke<PayslipAdded>("other_add_waiting", { token }),
  otherEdit: (id: string, change: OtherEdit) => invoke<string | null>("other_edit", { id, change }),
  otherDelete: (id: string) => invoke<string>("other_delete", { id }),
  payslipView: (id: string) => invoke<PayslipView>("payslip_view", { id }),
  payslipAdd: (year: number, month: number) => invoke<PayslipAdded>("payslip_add", { year, month }),
  payslipAddPdf: (year: number, month: number) => invoke<PayslipAdded | null>("payslip_add_pdf", { year, month }),
  payslipAttach: (id: string) => invoke<string | null>("payslip_attach", { id }),
  payslipGuess: (token: string) => invoke<[number, number] | null>("payslip_guess", { token }),
  payslipAddWaiting: (token: string, year: number, month: number) => invoke<PayslipAdded>("payslip_add_waiting", { token, year, month }),
  payslipEdit: (id: string, change: PayslipEdit) => invoke<string | null>("payslip_edit", { id, change }),
  payslipDelete: (id: string) => invoke<string>("payslip_delete", { id }),
  /** What happened to the rules while the app started; empty after the first call. */
  rulesTakeNotices: () => invoke<string[]>("rules_take_notices"),
  /** Asks for a statement PDF and reads it; null when the panel was cancelled. */
  statementImportChoose: () => invoke<ImportPreview | null>("statement_import_choose"),
  /** The label of the import. */
  statementImportCommit: (token: string) => invoke<string>("statement_import_commit", { token }),
  statementImportCancel: (token: string) => invoke<void>("statement_import_cancel", { token }),
  /** `query` keeps the accounts whose name contains it. */
  statementsCoverage: (query: string, year?: number) => invoke<Coverage>("statements_coverage", { query, year: year ?? null }),
  /** `query` keeps the lines that contain it. */
  accountLines: (accountId: string | null, query: string, filter: LineFilter) => invoke<AccountLines>("account_lines", { accountId, query, filter }),
  /** `query` filters the rows. */
  yearPage: (year: number, query: string) => invoke<YearPage>("year_page", { year, query }),
  /** The label of the change, or null when nothing changed. */
  yearAnswer: (year: number, question: string, value: string) => invoke<string | null>("year_answer", { year, question, value }),
  yearCategories: (year: number) => invoke<CategoryChoice[]>("year_categories", { year }),
  /** The label of the change, or null when nothing changed. */
  yearSetCategoryShown: (year: number, key: string, shown: boolean) => invoke<string | null>("year_set_category_shown", { year, key, shown }),
  yearOpenLink: (year: number, key: string) => invoke<void>("year_open_link", { year, key }),
  /** Adds an amount or a trip; the label of the change. */
  yearEntryAdd: (year: number, entry: NewEntry) => invoke<string>("year_entry_add", { year, entry }),
  yearEntryDelete: (year: number, id: string) => invoke<string>("year_entry_delete", { year, id }),
  /** Attaches the PDF chosen under `token` to an amount; the label of the change. */
  yearEntryAttach: (year: number, id: string, token: string) => invoke<string>("year_entry_attach", { year, id, token }),
  /** Asks for an evidence PDF and keeps it under a token; null when cancelled. */
  yearEvidenceChoose: () => invoke<EvidenceChoice | null>("year_evidence_choose"),
  yearEvidenceOpen: (year: number, id: string) => invoke<void>("year_evidence_open", { year, id }),
  /** What blocks closing the year, and what only warns. */
  yearCloseCheck: (year: number) => invoke<CloseCheck>("year_close_check", { year }),
  /** Closes the year with its snapshot and summary PDF; the label of the change. */
  yearClose: (year: number) => invoke<string>("year_close", { year }),
  yearReopen: (year: number) => invoke<string>("year_reopen", { year }),
  yearOpenSnapshot: (year: number) => invoke<void>("year_open_snapshot", { year }),
  /** Asks where to save the summary PDF; false when cancelled. */
  yearExportContents: (year: number) => invoke<BundleContents>("year_export_contents", { year }),
  yearExport: (year: number, parts: BundleParts) => invoke<boolean>("year_export", { year, parts }),
  yearNotes: (year: number) => invoke<YearNotes>("year_notes", { year }),
  yearNotesSave: (year: number, text: string) => invoke<string | null>("year_notes_save", { year, text }),
  /** Where else the filter text turns up. */
  searchElsewhere: (query: string) => invoke<Elsewhere[]>("search_elsewhere", { query }),
  rulesView: () => invoke<RulesView>("rules_view"),
  /** Adds a rule (`id` null) or changes one; the label of the change. */
  ruleSave: (id: string | null, form: RuleForm) => invoke<string>("rule_save", { id, form }),
  ruleDelete: (id: string) => invoke<string>("rule_delete", { id }),
  /** What the sheet's rule would match before it is saved. */
  rulePreview: (form: RuleForm) => invoke<RulePreview>("rule_preview", { form }),
  /** How many lines changed, in words. */
  rulesRerun: () => invoke<string>("rules_rerun"),
  reviewQueue: (accountId: string | null, query: string, filter: LineFilter) => invoke<ReviewQueue>("review_queue", { accountId, query, filter }),
  lineDetails: (lineId: string) => invoke<LineDetails>("line_details", { lineId }),
  /** Asks for a PDF and reads it; null when the panel was cancelled. Opened for bank line `lineId` or item
   *  `itemKey`, the preview starts on them. */
  documentAddChoose: (lineId: string | null = null, itemKey: string | null = null) => invoke<AddPreview | null>("document_add_choose", { lineId, itemKey }),
  /** The label of the change. */
  documentAddCommit: (input: AddInput) => invoke<PayslipAdded>("document_add_commit", { input }),
  documentAddCancel: (token: string) => invoke<void>("document_add_cancel", { token }),
  /** What a bank line counts as with an item; null without a line. */
  documentView: (id: string) => invoke<DocumentView>("document_view", { id }),
  /** Changes one field of a draft; the label of the change, or null when nothing changed. */
  documentEdit: (id: string, change: DocumentEdit) => invoke<string | null>("document_edit", { id, change }),
  documentReplacePdf: (id: string) => invoke<string | null>("document_replace_pdf", { id }),
  documentLineOptions: (id: string, query: string) => invoke<LineChoice[]>("document_line_options", { id, query }),
  /** Finish, Unlock, Exclude or Restore; the label of the change. */
  documentStep: (id: string, step: DocumentStep) => invoke<string>("document_step", { id, step }),
  documentContinue: (id: string) => invoke<Continued>("document_continue", { id }),
  /** Deletes an excluded document for good; the label of the change. */
  documentDelete: (id: string, reason: string, understood: boolean) => invoke<string>("document_delete", { id, reason, understood }),
  documentHistory: (id: string) => invoke<HistoryEntry[]>("document_history", { id }),
  yearLog: (year: number, query: string) => invoke<HistoryEntry[]>("year_log", { year, query }),
  archiveList: (year: number) => invoke<ArchivedDocument[]>("archive_list", { year }),
  deletionLog: () => invoke<DeletionView[]>("deletion_log"),
  documentsList: (query: string) => invoke<DocumentGroup[]>("documents_list", { query }),
  /** The drafts of a year without a bank line, to give a bank line its invoice. */
  documentsOpen: (year: number) => invoke<OpenDocument[]>("documents_open", { year }),
  /** The account a bank line belongs to. */
  lineAccount: (lineId: string) => invoke<string>("line_account", { lineId }),
  vendorsView: () => invoke<VendorsView>("vendors_view"),
  /** The label of the change. */
  vendorChange: (id: string, change: VendorChange) => invoke<string | null>("vendor_change", { id, change }),
  documentEstimate: (lineId: string | null, itemKey: string | null) => invoke<Estimate | null>("document_estimate", { lineId, itemKey }),
  /** Decides a line by hand; `always` also adds a rule matching `term` (text of the line; null: its key). The
   *  label of the change. `subscriptionId` links a Subscription decision. */
  reviewDecide: (lineId: string, action: Action, itemKey: string | null, subscriptionId: string | null, always: boolean, term: string | null = null) =>
    invoke<string>("review_decide", { lineId, action, itemKey, subscriptionId, always, term }),
  todayView: () => invoke<TodayView>("today_view"),
  /** Checks every stored PDF now. */
  filesVerify: () => invoke<FileCheck>("files_verify"),
  /** The last file check since launch; null before the first. */
  filesLastCheck: () => invoke<LastFileCheck | null>("files_last_check"),
  statusView: () => invoke<StatusGroup[]>("status_view"),
  /** Opens Settings at a page or row id. */
  /** Whether Time Machine backs up the data folder; null when it can't say. */
  backupIncluded: () => invoke<boolean | null>("backup_included"),
  settingsShow: (page: string) => invoke<void>("settings_show", { page }),
  /** `query` keeps the subscriptions whose name or category contains it; `category` only those in it. */
  subscriptionsView: (query: string, category: string | null = null) => invoke<SubscriptionsView>("subscriptions_view", { query, category }),
  subscriptionDetail: (id: string) => invoke<SubscriptionDetail>("subscription_detail", { id }),
  /** Adds a subscription (`id` null) or fixes one; the label of the change. */
  subscriptionSave: (id: string | null, form: SubscriptionForm) => invoke<string>("subscription_save", { id, form }),
  subscriptionChangePlan: (id: string, form: PlanForm) => invoke<string>("subscription_change_plan", { id, form }),
  /** Ends a subscription today (`ended`), or resumes it. */
  subscriptionSetEnded: (id: string, ended: boolean) => invoke<string>("subscription_set_ended", { id, ended }),
  subscriptionDelete: (id: string) => invoke<string>("subscription_delete", { id }),
  subscriptionMatchCount: (form: SubscriptionForm) => invoke<MatchCount>("subscription_match_count", { form }),
  /** What the New sheet starts from: empty, or from bank line `lineId` with `term` (text of the line) as its match
   *  text. */
  subscriptionNewForm: (lineId: string | null = null, term: string | null = null) => invoke<SubscriptionForm>("subscription_new_form", { lineId, term }),
  /** What Change Plan starts from; `lineId` is the bank line it was opened from. */
  subscriptionPlanForm: (id: string, lineId: string | null = null) => invoke<PlanForm>("subscription_plan_form", { id, lineId }),
  /** The last day of the current plan when the next starts on `start`, formatted; null for no date. */
  /** Opens `url`, a link in the subscription's notes, in the browser. */
  subscriptionOpenLink: (id: string, url: string) => invoke<void>("subscription_open_link", { id, url }),
  subscriptionPlanEnds: (start: string) => invoke<string | null>("subscription_plan_ends", { start }),
  /** Finds and checks the PDF; the token places it with `pdfViewShow`. */
  pdfViewPrepare: (source: PdfSource) => invoke<number>("pdf_view_prepare", { source }),
  pdfViewShow: (token: number, frame: Frame) => invoke<void>("pdf_view_show", { token, frame }),
  pdfViewMove: (frame: Frame) => invoke<void>("pdf_view_move", { frame }),
  pdfViewHide: () => invoke<void>("pdf_view_hide"),
  pdfViewCover: (covers: Covers) => invoke<void>("pdf_view_cover", { covers }),
  /** Every PDF of `kind` in the order of the list it was opened from: `year` the tax year a document came from,
   *  `query` that list's filter, `byMonth` a tax year page listing by month. */
  pdfSequence: (kind: SourceKind, year: number | null, query: string, byMonth: boolean) => invoke<Target[]>("pdf_sequence", { kind, year, query, byMonth }),
  /** A page (1-based) of a known PDF as an image URL, served by Rust's `pdf-page` scheme. */
  pdfPageUrl: (source: PdfSource, page: number, width: number) => `pdf-page://localhost/${source.kind}/${encodeURIComponent(source.id)}/${page}.png?w=${Math.round(width)}`,
  listen: <E extends EventName>(event: E, handler: (payload: EventPayloads[E]) => void): Promise<UnlistenFn> =>
    listen<EventPayloads[E]>(event, (e) => handler(e.payload)),
};

/** Every `ErrorKind` Rust sends; the `Record` makes the compiler check the list is complete. */
const ERROR_KINDS: Record<ErrorKind, true> = {
  io: true,
  invalid_input: true,
  not_found: true,
  internal: true,
};

export function toAppError(e: unknown): AppError {
  if (typeof e !== "object" || e === null || !("message" in e)) return { kind: "io", message: String(e) };
  const message = String(e.message);
  if ("kind" in e && Object.hasOwn(ERROR_KINDS, String(e.kind))) return { ...e, message } as AppError;
  return { kind: "io", message };
}

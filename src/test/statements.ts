import type { AccountCoverage, AccountLines, Coverage, DayCover, DayState, ImportPreview, LineDetails, LineView,StatementGroup } from "../api";

/** A demo statement read and waiting in the Import sheet, with `patch` applied. */
export function importPreview(patch: Partial<ImportPreview> = {}): ImportPreview {
  return {
    token: "tok-1",
    fileName: "statement-010-2026.pdf",
    summary: "Kontoauszug Nr. 010/2026 · 4 pages · 1 Nov – 10 Nov 2026",
    accountName: "Private",
    lines: 42,
    balance: "1,412.30 + 2,250.00 − 1,986.44 = 1,675.86",
    chain: "continues",
    chainTitle: "Follows statement Nr. 009/2026",
    chainDetail: "Opening balance matches the previous closing balance.",
    file: "statements/2026/2026-11-10 Private.pdf",
    statements: 1,
    skipped: null,
    ...patch,
  };
}

/** A demo account row of the coverage table, with `patch` applied. */
export function accountCoverage(patch: Partial<AccountCoverage> = {}): AccountCoverage {
  return {
    id: "acc-1",
    name: "Private",
    letter: "P",
    tone: 0,
    last: "Nr. 010 · until 10 Nov",
    state: "ok",
    stateLabel: "Up to date",
    days: [
      day("2026-01-01", "outside"),
      day("2026-10-31", "done", 0, "31 Oct: no lines"),
      day("2026-11-01", "done", 2, "1 Nov: 3 lines"),
      day("2026-11-02", "waiting", 0, "2 Nov: 2 lines to review"),
      day("2026-11-03", "missing", 0, "3 Nov: no statement"),
      day("2026-11-10", "pending", 0, "10 Nov: not imported yet"),
      day("2026-11-11", "later", 0, "11 Nov: not yet"),
    ],
    note: null,
    toReview: 0,
    ...patch,
  };
}

/** A demo day of the coverage grid; `outside` days have no tip. */
export function day(date: string, state: DayState, level = 0, tip = state === "outside" ? "" : `${date}: ${state}`): DayCover {
  return { date, state, level, tip };
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** A demo coverage of 2026 with its twelve month heads and today on 10 Nov, with `patch` applied; `toReview` sums the accounts' unless given. */
export function coverage(patch: Partial<Coverage> = {}): Coverage {
  const accounts = patch.accounts ?? [accountCoverage()];
  return {
    year: 2026,
    years: [2025, 2026],
    months: MONTHS.map((label, i) => ({ label, january: i === 0, column: i * 4 })),
    lead: 3,
    weeks: 53,
    today: "2026-11-10",
    toReview: accounts.reduce((sum, a) => sum + a.toReview, 0),
    ...patch,
    accounts,
  };
}

/** A demo line of a statement, with `patch` applied. */
export function lineView(patch: Partial<LineView> = {}): LineView {
  return { id: "line-1", date: "10 Nov", title: "Example Market", original: null, amount: "−€22.48", credit: false, transfer: false, status: "ignored", note: null, action: "ignore", itemKey: null, subscriptionId: null, documents: [], ...patch };
}

/** A demo line's details as the sheet shows them, with `patch` applied. */
export function lineDetails(patch: Partial<LineDetails> = {}): LineDetails {
  return { accountName: "Private", accountLetter: "P", accountTone: 0, date: "Tue, 10 Nov 2026", title: "Example Market", amount: "−€22.48", original: null, raw: "Example Market\nCard payment 10.11.", ...patch };
}

/** A demo statement group, with `patch` applied. */
export function statementGroup(patch: Partial<StatementGroup> = {}): StatementGroup {
  return { id: "st-1", label: "Nr. 010/2026", range: "1 Nov – 10 Nov", count: "1 line", missingBefore: null, lines: [lineView()], ...patch };
}

/** A demo account's lines, with `patch` applied. */
export function accountLines(patch: Partial<AccountLines> = {}): AccountLines {
  return { id: "acc-1", name: "Private", ibanMasked: "AT•• •••• 0001", months: [], items: [], subscriptions: [], summary: null, groups: [statementGroup()], ...patch };
}

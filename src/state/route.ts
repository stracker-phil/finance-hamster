import type { AttentionKind, DocumentsTab, LineFilter, PdfSource, YearView } from "../api";

/** The Account page's filter text and filter that Review was started from; it shows only the lines they keep. */
export type ReviewBatch = { query: string; lineFilter: LineFilter };

/** Every page of the main window and what it needs to show. */
export type Route =
  | { page: "today" }
  /** `subscriptionId` opens its panel. */
  | { page: "subscriptions"; subscriptionId?: string }
  /** `year` shows that calendar year's months; without it, the year chosen last. */
  | { page: "statements"; year?: number }
  /** `tab` opens one kind of document; without it, the tab opened last. */
  | { page: "documents"; tab?: DocumentsTab }
  | { page: "statement"; statementId: string }
  | { page: "other"; otherId: string }
  /** `lineId` is the line Review shows; without it, the first waiting line. `accountId` reviews only that account's,
   *  `batch` only the lines a filtered Account page listed. */
  | { page: "review"; lineId?: string; accountId?: string; batch?: ReviewBatch }
  /** `statementId` scrolls to that statement's lines; a null `accountId` lists every account's. */
  /** `lineId` scrolls that line to the middle and flashes it; `edit` also opens its change sheet. */
  | { page: "account"; accountId: string | null; statementId?: string; lineId?: string; edit?: boolean }
  /** `attention` shows only what needs attention of that kind; `view` is the chosen list, else the state's default. */
  | { page: "year"; year: number; attention?: AttentionKind; view?: YearView }
  /** `year` is the tax year it was opened from; null when opened from Documents. */
  | { page: "document"; documentId: string; year: number | null }
  | { page: "payslip"; payslipId: string }
  | { page: "log"; year: number }
  | { page: "archive"; year: number };

export type PageId = Route["page"];

export type { YearView };

/** The kept PDF a document's page shows; null for other pages. */
export function pdfSourceOf(route: Route): PdfSource | null {
  switch (route.page) {
    case "document":
      return { kind: "document", id: route.documentId };
    case "statement":
      return { kind: "statement", id: route.statementId };
    case "payslip":
      return { kind: "payslip", id: route.payslipId };
    case "other":
      return { kind: "other", id: route.otherId };
    default:
      return null;
  }
}

export const HOME: Route = { page: "today" };

/** The sidebar's pages, as Go → ⌘1 to ⌘4 and their rows open them. */
export const SIDEBAR_PAGES = {
  today: HOME,
  subscriptions: { page: "subscriptions" },
  statements: { page: "statements" },
  documents: { page: "documents" },
} satisfies Record<string, Route>;

/** The sidebar row a page belongs to: a nested page keeps its parent's row selected. */
export function sidebarKey(route: Route): string {
  const parent = parentOf(route);
  if (parent) return sidebarKey(parent);
  return route.page === "year" ? `year:${route.year}` : route.page;
}

/** Routes are flat objects; equal when they hold the same keys with the same values, in any order. Absent and
 *  undefined keys count the same. */
export const sameRoute = (a: Route, b: Route) => {
  const entries = (r: Route) => Object.entries(r).filter(([, v]) => v !== undefined);
  const ea = entries(a);
  const fields = new Map(entries(b));
  return ea.length === fields.size && ea.every(([k, v]) => fields.get(k) === v);
};

/** The page a nested page belongs to, where leaving it goes without history; null for the sidebar's pages. */
export function parentOf(route: Route): Route | null {
  switch (route.page) {
    case "document":
      return route.year === null ? { page: "documents", tab: "invoices" } : { page: "year", year: route.year };
    case "payslip":
      return { page: "documents", tab: "payslips" };
    case "statement":
      return { page: "documents", tab: "statements" };
    case "other":
      return { page: "documents", tab: "other" };
    case "review":
    case "account":
      return { page: "statements" };
    case "log":
    case "archive":
      return { page: "year", year: route.year };
    default:
      return null;
  }
}

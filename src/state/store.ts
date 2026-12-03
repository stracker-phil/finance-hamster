import type { AddPreview, DocumentsTab, ImportPreview, LineFilter, PlanForm, ReviewLine, SubscriptionForm } from "../api";
import { EMPTY_FILTER } from "../statements/filter/conditions";
import { create } from "zustand";
import type { MenuAt, MenuEntry, OpenMenu } from "../components/menu/types";
import { t } from "../i18n";
import { HOME, parentOf, sameRoute, type Route } from "./route";

export type ToastKind = "success" | "info" | "error";

/** What a PDF in the Add sheet becomes. */
export type AddKind = "invoice" | "payslip" | "other";

/** New starts empty or from a bank line; Edit and Change Plan start from the subscription. */
export type SubscriptionSheet =
  | { kind: "new"; form: SubscriptionForm; source?: ReviewLine }
  | { kind: "edit"; id: string; form: SubscriptionForm }
  | { kind: "plan"; id: string; name: string; currentPlan: string; form: PlanForm; source?: ReviewLine };

export type YearSheet = { kind: "close" | "categories" | "export"; year: number };

/** An overlay above the native PDF preview: a sheet hides it, a popover or float is cut out of it. While a
 *  popover (a menu) is open, clicks on the preview go to the page, so they close it. */
export interface PdfCover {
  kind: "sheet" | "popover" | "float";
  element: HTMLElement | null;
}

export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
  /** How often the same message came in a row; shown as ×N instead of a second toast. */
  count: number;
  action?: { label: string; run: () => void };
}

/** A question that interrupts before something is lost. */
export interface Confirmation {
  title: string;
  text: string;
  /** The destructive button's label, e.g. "Delete". */
  action: string;
  /** The action adds rather than loses something: a plain primary button instead of the red one. */
  safe?: boolean;
  answer: (confirmed: boolean) => void;
}

/** UI-only state of the main window; data reads go through TanStack Query (ADR 0014). */
export interface AppStore {
  route: Route;
  back: Visit[];
  forward: Visit[];
  /** Where the current page's list starts scrolled: 0 on a new visit, the left position on Back or Forward. */
  scroll: number;
  /** The page's list scrolled to `top`; kept for the history without a render. */
  noteScroll: (top: number) => void;
  navigate: (route: Route) => void;
  goBack: () => void;
  goForward: () => void;
  /** The row a return visit focuses again: its `data-row`; null on a new visit. */
  focusRow: string | null;
  /** Shows `route` in place of the current one, keeping history, filter and scroll: a choice within the page. `top`
   *  starts it at the top, for a choice that shows other content (a tab, a year). */
  replaceRoute: (route: Route, options?: { top: boolean }) => void;
  /** Leaves a nested page for the page it was opened from, else its parent; false on the sidebar's pages. `forget`
   *  drops the left page from the history, for one that is gone. */
  leave: (options?: { forget: boolean }) => boolean;

  paletteOpen: boolean;
  /** The text the palette opens with: what the filter field held when ⌘↩ searched everywhere. */
  paletteQuery: string;
  searchEverywhere: (query: string) => void;
  setPaletteOpen: (open: boolean) => void;

  /** The header's filter text; a new visit starts without one, Back and Forward bring it back. */
  filter: string;
  setFilter: (filter: string) => void;
  /** The Account page's filter, the same on every account's list, for the rest of the session (ADR 0070). */
  lineFilter: LineFilter;
  setLineFilter: (filter: LineFilter) => void;

  toasts: Toast[];
  showToast: (kind: ToastKind, message: string, action?: Toast["action"]) => void;
  dismissToast: (id: number) => void;

  /** A read statement waiting in the Import sheet. */
  importPreview: ImportPreview | null;
  addPreview: AddPreview | null;
  /** Told the new document's label once the open Add Document sheet adds it; never on cancel. */
  /** The kind the open Add sheet starts on. */
  addKind: AddKind;
  setAddPreview: (preview: AddPreview | null, kind?: AddKind) => void;
  /** The tab Dokumente showed last in this session, however it was reached. */
  documentsTab: DocumentsTab;
  /** The year Accounts showed last in this session; null for this year. */
  statementsYear: number | null;
  /** Whether Subscriptions shows its ended ones, for the rest of the session. */
  endedOpen: boolean;
  setEndedOpen: (open: boolean) => void;
  /** The category Subscriptions is narrowed to, for the rest of the session; "" for the ones without one. */
  subsCategory: string | null;
  setSubsCategory: (category: string | null) => void;
  /** The open New, Edit or Change Plan sheet of a subscription. */
  subscriptionSheet: SubscriptionSheet | null;
  setSubscriptionSheet: (sheet: SubscriptionSheet | null) => void;
  /** The open Close Year, Categories or Export sheet of a tax year. */
  yearSheet: YearSheet | null;
  setYearSheet: (sheet: YearSheet | null) => void;
  setImportPreview: (preview: ImportPreview | null) => void;

  /** The open overlays above the native PDF preview (ADR 0057). */
  pdfCovers: PdfCover[];
  coverPdf: (cover: PdfCover) => void;
  uncoverPdf: (cover: PdfCover) => void;

  /** The one open menu (ADR 0030). */
  menu: OpenMenu | null;
  /** Shows a menu, replacing an open one; opening it again on the same element closes it. */
  openMenu: (entries: MenuEntry[], at: MenuAt, label?: string) => void;
  closeMenu: () => void;

  /** Back to Today with nothing open and nothing remembered from the profile before (ADR 0061). */
  leaveProfile: () => void;

  confirmation: Confirmation | null;
  /** Shows the sheet; resolves true when the owner confirms, false on Cancel or Escape. A new question
   *  replaces an open one, which resolves false. */
  confirm: (question: Omit<Confirmation, "answer">) => Promise<boolean>;
}

/** A page left for another, as Back or Forward returns to it. */
export interface Visit {
  route: Route;
  filter: string;
  scroll: number;
  /** The focused row's `data-row`, if a row had the focus. */
  focus?: string | null;
}

let scrolledTo = 0;

/** Where `leave` goes: the page a nested page was opened from, else its parent; null on the sidebar's pages. */
export function leaveTarget({ route, back }: Pick<AppStore, "route" | "back">): Route | null {
  const parent = parentOf(route);
  return parent && (back.at(-1)?.route ?? parent);
}

/** The `data-row` of the page's focused row; null when no row has the focus. */
const focusedRow = () => {
  const focused = document.activeElement;
  return focused instanceof HTMLElement && focused.closest(".page") ? focused.dataset.row || null : null;
};

const leaving = (): Visit => {
  const { route, filter } = useStore.getState();
  return { route, filter, scroll: scrolledTo, focus: focusedRow() };
};

/** `route` with what a sidebar row or command leaves out filled in, so each history entry names what it shows: the tab
 *  and year chosen last, and the current page's own choice when it asks for the page already shown. */
const resolve = (route: Route): Route => {
  const { route: current, documentsTab, statementsYear } = useStore.getState();
  switch (route.page) {
    case "documents":
      return route.tab ? route : { ...route, tab: documentsTab };
    case "statements":
      return route.year !== undefined || statementsYear === null ? route : { ...route, year: statementsYear };
    case "year":
      return route.view || current.page !== "year" || current.year !== route.year ? route : { ...route, view: current.view };
    case "review":
      return route.lineId || current.page !== "review" || current.accountId !== route.accountId ? route : current;
    default:
      return route;
  }
};

/** What showing `route` leaves remembered for a later visit to the same page without a tab or year. */
const remembered = (route: Route): Partial<AppStore> => {
  if (route.page === "documents" && route.tab) return { documentsTab: route.tab };
  if (route.page === "statements" && route.year !== undefined) return { statementsYear: route.year };
  return {};
};

/** A new visit to `route`: no filter, at the top. */
const arrive = (route: Route) => {
  scrolledTo = 0;
  return { route, filter: "", scroll: 0, focusRow: null, ...remembered(route) };
};

const returnTo = ({ route, filter, scroll, focus }: Visit) => {
  scrolledTo = scroll;
  return { route, filter, scroll, focusRow: focus ?? null, ...remembered(route) };
};

let nextToastId = 1;
let nextMenuId = 1;

/** A plain toast equal to the last one adds to its count instead of stacking. */
const repeats = (last: Toast, kind: ToastKind, message: string, action?: Toast["action"]) =>
  !action && !last.action && last.kind === kind && last.message === message;

/** Where a session starts, and where a profile switch returns to (`leaveProfile`). */
const SESSION_START = {
  route: HOME,
  back: [],
  forward: [],
  scroll: 0,
  focusRow: null,
  filter: "",
  lineFilter: EMPTY_FILTER,
  toasts: [],
  paletteOpen: false,
  paletteQuery: "",
  importPreview: null,
  addPreview: null,
  addKind: "invoice",
  documentsTab: "invoices",
  statementsYear: null,
  endedOpen: false,
  subsCategory: null,
  subscriptionSheet: null,
  yearSheet: null,
  menu: null,
} satisfies Partial<AppStore>;

export const useStore = create<AppStore>((set, get) => ({
  ...SESSION_START,
  navigate: (asked) => {
    const route = resolve(asked);
    const { route: current, back } = get();
    if (sameRoute(route, current)) return;
    // Another subscription's panel, or none, is a choice within the page, as its rows make it.
    if (route.page === "subscriptions" && current.page === "subscriptions") return get().replaceRoute(route);
    const left = leaving();
    set({ ...arrive(route), back: [...back, left], forward: [] });
  },
  goBack: () => {
    const { back, forward } = get();
    const previous = back.at(-1);
    if (!previous) return;
    const left = leaving();
    set({ ...returnTo(previous), back: back.slice(0, -1), forward: [left, ...forward] });
  },
  goForward: () => {
    const { back, forward } = get();
    const [next, ...rest] = forward;
    if (!next) return;
    const left = leaving();
    set({ ...returnTo(next), back: [...back, left], forward: rest });
  },
  replaceRoute: (asked, options) => {
    if (options?.top) scrolledTo = 0;
    const route = resolve(asked);
    set({ route, scroll: scrolledTo, focusRow: null, ...remembered(route) });
  },
  leave: (options) => {
    const { route, back, forward } = get();
    const target = leaveTarget({ route, back });
    if (!target) return false;
    const left = options?.forget ? [] : [leaving()];
    const previous = back.at(-1);
    if (previous) set({ ...returnTo(previous), back: back.slice(0, -1), forward: [...left, ...forward] });
    else set({ ...arrive(resolve(target)), back: left, forward: [] });
    return true;
  },
  noteScroll: (top) => {
    scrolledTo = top;
  },

  searchEverywhere: (paletteQuery) => set({ paletteOpen: true, paletteQuery }),
  setPaletteOpen: (paletteOpen) => set({ paletteOpen, paletteQuery: "" }),

  setFilter: (filter) => set({ filter }),
  setLineFilter: (lineFilter) => set({ lineFilter }),

  showToast: (kind, message, action) => {
    const toasts = get().toasts;
    const last = toasts.at(-1);
    if (last && repeats(last, kind, message, action)) {
      set({ toasts: [...toasts.slice(0, -1), { ...last, id: nextToastId++, count: last.count + 1 }] });
      return;
    }
    set({ toasts: [...toasts, { id: nextToastId++, kind, message, count: 1, action }] });
  },
  dismissToast: (id) => set({ toasts: get().toasts.filter((t) => t.id !== id) }),

  setAddPreview: (addPreview, kind = "invoice") => set({ addPreview, addKind: kind }),
  setEndedOpen: (endedOpen) => set({ endedOpen }),
  setSubsCategory: (subsCategory) => set({ subsCategory }),
  setSubscriptionSheet: (subscriptionSheet) => set({ subscriptionSheet }),
  setYearSheet: (yearSheet) => set({ yearSheet }),
  setImportPreview: (importPreview) => set({ importPreview }),

  pdfCovers: [],
  coverPdf: (cover) => set({ pdfCovers: [...get().pdfCovers, cover] }),
  uncoverPdf: (cover) => set({ pdfCovers: get().pdfCovers.filter((c) => c !== cover) }),

  openMenu: (entries, at, label = t().components.menu) => {
    if (at instanceof HTMLElement && get().menu?.at === at) return set({ menu: null });
    const focused = document.activeElement;
    const opener = at instanceof HTMLElement ? at : focused instanceof HTMLElement && focused !== document.body ? focused : null;
    set({ menu: { id: nextMenuId++, entries, at, label, opener } });
  },
  closeMenu: () => set({ menu: null }),

  leaveProfile: () => {
    get().confirmation?.answer(false);
    scrolledTo = 0;
    set(SESSION_START);
  },

  confirmation: null,
  confirm: (question) =>
    new Promise<boolean>((resolve) => {
      get().confirmation?.answer(false);
      set({
        confirmation: {
          ...question,
          answer: (confirmed) => {
            set({ confirmation: null });
            resolve(confirmed);
          },
        },
      });
    }),
}));

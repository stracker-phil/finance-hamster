import { api, type TaxYear } from "../api";
import { showError, undoToast } from "../lib/undoToast";
import { queryClient } from "../queries/queryClient";
import { TAX_YEARS_KEY } from "../queries/taxYears";
import type { Route } from "../state/route";
import { useStore } from "../state/store";
import { t } from "../i18n";

/** The tax year a page belongs to; null for pages of no single year. */
function yearOf(route: Route): number | null {
  switch (route.page) {
    case "year":
    case "log":
    case "archive":
      return route.year;
    case "document":
      return route.year;
    default:
      return null;
  }
}

/** The tax year shown, else the newest one; undefined while there is none. */
async function yearInView(): Promise<TaxYear | undefined> {
  const years = await queryClient.ensureQueryData({ queryKey: TAX_YEARS_KEY, queryFn: api.listTaxYears });
  const shown = yearOf(useStore.getState().route);
  return years.find((y) => y.year === shown) ?? years[0];
}

export async function reopen(year: number) {
  const text = t().year.menu;
  const confirmed = await useStore.getState().confirm({ title: text.reopenTitle(year), text: text.reopenText, action: text.reopenAction });
  if (confirmed) api.yearReopen(year).then(undoToast).catch(showError);
}

export function exportYear(year: number) {
  api
    .yearExportSummary(year)
    .then((saved) => saved && useStore.getState().showToast("success", t().year.menu.exported(year)))
    .catch(showError);
}

export const openLog = (year: number) => useStore.getState().navigate({ page: "log", year });
export const openArchive = (year: number) => useStore.getState().navigate({ page: "archive", year });
export const openRuleset = (year: number) => void api.settingsShow(`taxrules/${year}`).catch(showError);
export const openSnapshot = (year: number) => void api.yearOpenSnapshot(year).catch(showError);
export const startClose = (year: number) => useStore.getState().setYearSheet({ kind: "close", year });
export const chooseCategories = (year: number) => useStore.getState().setYearSheet({ kind: "categories", year });

/** Runs `action` on the tax year in view; one that needs a closed or an open year says why it can't run. */
function onYearInView(action: (year: number) => void, needs?: "open" | "closed") {
  return () =>
    void yearInView()
      .then((taxYear) => {
        if (!taxYear) return;
        const closed = taxYear.state === "closed";
        const text = t().year.menu;
        if (needs === "closed" && !closed) useStore.getState().showToast("error", text.notClosed(taxYear.year));
        else if (needs === "open" && closed) useStore.getState().showToast("error", text.alreadyClosed(taxYear.year));
        else action(taxYear.year);
      })
      .catch(showError);
}

/** The page handlers of the `year:` commands. */
export const YEAR_HANDLERS: Record<string, () => void> = {
  "year:export": onYearInView(exportYear),
  "year:categories": onYearInView(chooseCategories),
  "year:ruleset": onYearInView(openRuleset),
  "year:log": onYearInView(openLog),
  "year:archive": onYearInView(openArchive),
  "year:snapshot": onYearInView(openSnapshot, "closed"),
  "year:close": onYearInView(startClose, "open"),
  "year:reopen": onYearInView((year) => void reopen(year), "closed"),
};

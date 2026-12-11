import { useEffect } from "react";
import { api } from "../api";
import { isTypingTarget, keysCovered } from "./pageKeys";
import { FILTER_FIELD_ID } from "../pages/pages";
import { SIDEBAR_PAGES } from "../state/route";
import { startAddDocument, startAddOther, startAddPayslip } from "../documents/addFlow";
import { startImport } from "../statements/importFlow";
import { newSubscription } from "../subscriptions/flow";
import { togglePayslipPanel } from "../payslips/flow";
import { queryClient } from "../queries/queryClient";
import { TAX_YEARS_KEY } from "../queries/taxYears";
import { useStore } from "../state/store";
import { undoChange } from "../lib/undoToast";
import { YEAR_HANDLERS } from "../year/yearActions";
import { copyLink } from "../links/copyLink";

type Handler = () => void;

/** ⌘Z in a text field undoes the typing; elsewhere the newest change. */
function undoOrRedo(which: "undo" | "redo") {
  if (isTypingTarget(document.activeElement)) document.execCommand(which);
  else undoChange(which);
}

/** Opens the `nth` tax year of the sidebar, newest first; nothing when there are fewer. */
function goToYear(nth: number) {
  queryClient
    .ensureQueryData({ queryKey: TAX_YEARS_KEY, queryFn: api.listTaxYears })
    .then((years) => {
      const year = years[nth - 1]?.year;
      if (year !== undefined) useStore.getState().navigate({ page: "year", year });
    })
    .catch(() => undefined);
}

/** What the main window does for each page command (`commands::COMMANDS` in Rust). */
const HANDLERS: Record<string, Handler> = {
  "edit:undo": () => undoOrRedo("undo"),
  "edit:redo": () => undoOrRedo("redo"),
  "edit:copy-link": copyLink,
  "go:today": () => useStore.getState().navigate(SIDEBAR_PAGES.today),
  "go:subscriptions": () => useStore.getState().navigate(SIDEBAR_PAGES.subscriptions),
  "go:statements": () => useStore.getState().navigate(SIDEBAR_PAGES.statements),
  "go:documents": () => useStore.getState().navigate(SIDEBAR_PAGES.documents),
  "go:review": () => useStore.getState().navigate({ page: "review" }),
  "go:year:newest": () => goToYear(1),
  "go:year:second": () => goToYear(2),
  "go:year:third": () => goToYear(3),
  "go:year:fourth": () => goToYear(4),
  "go:year:fifth": () => goToYear(5),
  "go:back": () => useStore.getState().goBack(),
  "go:forward": () => useStore.getState().goForward(),
  "palette:open": () => useStore.getState().setPaletteOpen(true),
  "statement:import": startImport,
  "document:add": startAddDocument,
  "payslip:add": startAddPayslip,
  "other:add": startAddOther,
  "subscription:new": newSubscription,
  "filter:focus": () => document.getElementById(FILTER_FIELD_ID)?.focus(),
  "view:payslips": togglePayslipPanel,
  ...YEAR_HANDLERS,
};

const isTextUndo = (id: string) => (id === "edit:undo" || id === "edit:redo") && isTypingTarget(document.activeElement);

/** Runs a page command; a covered page takes none, as it would act behind the cover, but undo in a field still
 *  edits its text. */
export function runPageCommand(id: string) {
  if (keysCovered() && !isTextUndo(id)) return;
  const handler: Handler | undefined = HANDLERS[id];
  if (handler) handler();
  else void api.logFrontendError(`No page handler for command ${id}`).catch(() => {});
}

/** Carries out the page commands Rust sends (menus, shortcuts, the palette, the CLI). */
export function usePageCommands() {
  useEffect(() => {
    const unlisten = api.listen("run_command", runPageCommand);
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, []);
}

import { MenuHost } from "../components/MenuHost";
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { ConfirmHost } from "../components/ConfirmSheet";
import { Toasts } from "../components/Toasts";
import { CommandPalette } from "../palette/CommandPalette";
import { FirstRun } from "../pages/FirstRun";
import { PageBody } from "../pages/PageBody";
import { useAccounts } from "../queries/accounts";
import { useSettings } from "../queries/settings";
import { useDetailTitle } from "../queries/neighbours";
import { useTaxYears } from "../queries/taxYears";
import { AddDocumentSheet } from "../documents/AddDocumentSheet";
import { ImportSheet } from "../statements/ImportSheet";
import { PlanSheetHost } from "../subscriptions/PlanSheet";
import { SubscriptionSheetHost } from "../subscriptions/SubscriptionSheet";
import { YearSheetHost } from "../year/YearSheetHost";
import { PlaceReporter } from "../links/PlaceReporter";
import { useStore } from "../state/store";
import { FilesBanner } from "./FilesBanner";
import { Header } from "./Header";
import { YearSidebarToggle } from "../year/YearSidebarToggle";
import { DocumentsTabs } from "../documents/DocumentsTabs";
import { DocumentStepper } from "../documents/DocumentStepper";
import { StatementsYear } from "../statements/StatementsYear";
import { pdfSourceOf, type Route } from "../state/route";
import { Sidebar } from "./Sidebar";
import { usePageScroll } from "./usePageScroll";
import { useWindowKeys } from "./useWindowKeys";
import { useCommandHandlers } from "../commands/pageCommands";
import { titleFor } from "./titles";
import { useT } from "../i18n";
import { LineFilterBar } from "../statements/filter/LineFilterBar";
import { toast, TooltipHost, useRecordedOverlays, useRecordedView } from "@burrow/ui";

/** The page's own controls beside the title. */
function headerControls(route: Route) {
  if (route.page === "documents") return <DocumentsTabs tab={route.tab} />;
  if (route.page === "statements") return <StatementsYear year={route.year} />;
  return undefined;
}

/** Before the filter field, where it never moves with the title: the panel toggle, or the steps between documents. */
function headerTrailing(route: Route) {
  if (route.page === "year") return <YearSidebarToggle />;
  if (route.page === "account") return <LineFilterBar accountId={route.accountId} />;
  return pdfSourceOf(route) ? <DocumentStepper route={route} /> : undefined;
}

/** The main window: sidebar, and the panel with the header over the current page; the first run while no
 *  account exists. */
export function Window() {
  const route = useStore((s) => s.route);
  useRecordedView(route.page);
  useRecordedOverlays();
  const { data: accounts } = useAccounts();
  const { data: settings } = useSettings();
  const { data: years = [] } = useTaxYears();
  const importPreview = useStore((s) => s.importPreview);
  const addPreview = useStore((s) => s.addPreview);
  const detailTitle = useDetailTitle(pdfSourceOf(route));
  const allTitle = useT().pages.account.allTitle;
  // Tax rules taken on before the window opened (a newer built-in version) are told once.
  useEffect(() => {
    api
      .rulesTakeNotices()
      .then((notices) => notices.forEach((n) => toast("success", n)))
      .catch(() => undefined);
  }, []);
  // Keeps the first run's second step showing once its account exists.
  const [finishingFirstRun, setFinishingFirstRun] = useState(false);
  const page = useRef<HTMLElement>(null);
  usePageScroll(page);
  useCommandHandlers();
  useWindowKeys();
  const importSheet = importPreview && <ImportSheet preview={importPreview} onImported={() => setFinishingFirstRun(false)} />;
  // A profile set up without transactions (ADR 0109) never needs an account.
  if ((accounts?.length === 0 && settings?.transactions !== false) || finishingFirstRun) {
    return (
      <div className="window window--first-run">
        <FirstRun onAccountAdded={() => setFinishingFirstRun(true)} onDone={() => setFinishingFirstRun(false)} />
        {importSheet}
        <Toasts />
        <MenuHost />
      </div>
    );
  }
  const accountName = route.page === "account" ? (route.accountId === null ? allTitle : accounts?.find((a) => a.id === route.accountId)?.name) : undefined;
  const pageName = accountName ?? detailTitle;
  const title = pageName ? { ...titleFor(route), title: pageName } : titleFor(route);
  return (
    <div className="window">
      <Sidebar years={years.map((y) => ({ year: y.year, closed: y.state === "closed" }))} />
      <main className="main">
        <div className="panel">
          <Header route={route} title={title} controls={headerControls(route)} trailing={headerTrailing(route)} />
          <FilesBanner />
          <section ref={page} className="page" aria-label={title.title}>
            <PageBody route={route} />
          </section>
        </div>
      </main>
      {importSheet}
      {addPreview && <AddDocumentSheet preview={addPreview} />}
      <SubscriptionSheetHost />
      <PlanSheetHost />
      <YearSheetHost />
      <PlaceReporter title={title.title} />
      <CommandPalette />
      <Toasts />
      <ConfirmHost />
      <MenuHost />
      <TooltipHost />
    </div>
  );
}

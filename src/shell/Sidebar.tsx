import { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { api } from "../api";
import { Icon, type IconName } from "../components/icons";
import { useT } from "../i18n";
import { runPageCommand, runVia, Sidebar as BurrowSidebar } from "@burrow/ui";
import { SIDEBAR_PAGES, sidebarKey, type Route } from "../state/route";
import { startAddDocument } from "../documents/addFlow";
import { useSettings } from "../queries/settings";
import { useCoverage } from "../queries/statements";
import { useStore } from "../state/store";
import { ProfileSwitcher } from "./ProfileSwitcher";
import { showError } from "../lib/undoToast";

interface SidebarYear {
  year: number;
  closed: boolean;
}

const NAV: { label: keyof typeof SIDEBAR_PAGES; icon: IconName }[] = [
  { label: "today", icon: "home" },
  { label: "subscriptions", icon: "repeat" },
  { label: "statements", icon: "stack" },
  { label: "documents", icon: "docs" },
];

const TRANSACTION_PAGES: (keyof typeof SIDEBAR_PAGES)[] = ["subscriptions", "statements"];

function NavArrows() {
  const canBack = useStore((s) => s.back.length > 0);
  const canForward = useStore((s) => s.forward.length > 0);
  const goBack = useStore((s) => s.goBack);
  const goForward = useStore((s) => s.goForward);
  const text = useT().shell.sidebar;
  return (
    <div className="sidebar__top" data-tauri-drag-region>
      <button className="icon-btn" onClick={goBack} disabled={!canBack} title={text.back}>
        <ChevronLeft size={16} />
      </button>
      <button className="icon-btn" onClick={goForward} disabled={!canForward} title={text.forward}>
        <ChevronRight size={16} />
      </button>
    </div>
  );
}

const openSettings = () => {
  api.runCommand("app:settings").catch(showError);
};

/** Whether a PDF is dragged anywhere over the window; macOS tells Rust, which tells the page. */
function useDropHover() {
  const [over, setOver] = useState(false);
  useEffect(() => {
    const unlisten = api.listen("drop_hover", setOver);
    return () => void unlisten.then((stop) => stop());
  }, []);
  return over;
}

/** Drop target for PDFs; it lights up while one is dragged anywhere over the window, where every drop lands. */
function DropZone() {
  const over = useDropHover();
  const text = useT().shell.sidebar;
  return (
    <div className={over ? "dropzone dropzone--over" : "dropzone"}>
      <span className="dropzone__icon">
        <Icon name="addDoc" size={18} />
      </span>
      <div className="dropzone__title">{over ? text.dropRelease : text.dropTitle}</div>
      <div className="dropzone__sub">{text.dropSub}</div>
      <button className="btn btn--small" onClick={startAddDocument}>
        {text.chooseFile}
      </button>
    </div>
  );
}

export function Sidebar({ years }: { years: SidebarYear[] }) {
  const route = useStore((s) => s.route);
  const navigate = useStore((s) => s.navigate);
  const current = sidebarKey(route);
  const { data: coverage } = useCoverage();
  const toReview = coverage?.toReview ?? 0;
  const { data: settings } = useSettings();
  // Without transactions (ADR 0109) there are no subscriptions or accounts to show.
  const nav = settings?.transactions === false ? NAV.filter((row) => !TRANSACTION_PAGES.includes(row.label)) : NAV;
  const isCurrent = (r: Route) => sidebarKey(r) === current;
  const { sidebar: text, titles } = useT().shell;
  return (
    <BurrowSidebar
      strip={false}
      scroll={false}
      header={<NavArrows />}
      footer={
        <>
          <button className="icon-btn" onClick={openSettings} title={text.settings}>
            <Icon name="settings" />
          </button>
          <ProfileSwitcher />
        </>
      }
      texts={{ label: text.label }}
    >
      <nav className="sidebar__nav">
        {nav.map((row) => (
          <button key={row.label} className="nav-row" aria-current={isCurrent(SIDEBAR_PAGES[row.label]) ? "page" : undefined} onClick={() => runVia("button", () => runPageCommand(`go:${row.label}`))}>
            <Icon name={row.icon} />
            <span className="nav-row__label">{titles[row.label]}</span>
            {row.label === "statements" && toReview > 0 && (
              <span className="nav-badge" aria-label={text.toReview(toReview)}>
                {toReview}
              </span>
            )}
          </button>
        ))}
      </nav>
      {years.length > 0 && (
        <>
          <div className="sidebar__caption">{text.taxYears}</div>
          <div className="sidebar__years">
            {years.map(({ year, closed }) => (
              <button key={year} className="nav-row" aria-current={isCurrent({ page: "year", year }) ? "page" : undefined} onClick={() => navigate({ page: "year", year })}>
                <span className={closed ? "year-tile" : "year-tile year-tile--open"}>&apos;{String(year).slice(2)}</span>
                <span className="nav-row__label">{titles.taxYear(year)}</span>
                <span className="nav-row__meta">{closed ? <Icon name="lock" size={11} strokeWidth={2.2} /> : text.open}</span>
              </button>
            ))}
          </div>
        </>
      )}
      <DropZone />
    </BurrowSidebar>
  );
}

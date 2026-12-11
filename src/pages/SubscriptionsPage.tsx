import { useEffect, useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import { usePageKeys } from "../commands/pageKeys";
import { LEAVE_KEY } from "../shell/useWindowKeys";
import { accountTone } from "../lib/accountTone";
import { useSubscriptions } from "../queries/subscriptions";
import { useStore } from "../state/store";
import { newSubscription, resumeSubscription } from "../subscriptions/flow";
import { Overview } from "../subscriptions/Overview";
import { SubscriptionPanel } from "../subscriptions/SubscriptionPanel";
import { merge, place, shown, type Placement, type RowChange, type ShownActive, type ShownEnded } from "../subscriptions/keptOrder";
import type { SubscriptionsView } from "../api";
import { EmptyPage } from "./EmptyPage";
import { useT } from "../i18n";

/** Shows a subscription's panel, or none; a choice within the page, so history, filter and scroll stay. */
const select = (subscriptionId: string | null) => useStore.getState().replaceRoute(subscriptionId ? { page: "subscriptions", subscriptionId } : { page: "subscriptions" });

const rowClass = (base: string, change: RowChange, selected: boolean) => `${base}${change ? " sub-row--changed" : ""}${selected ? " sub-row--selected" : ""}`;

/** An active subscription; one ended or deleted during this visit stays here, grayed, marked. */
function ActiveRow({ shown: { row, change }, selected }: { shown: ShownActive; selected: boolean }) {
  const text = useT().pages.subscriptions;
  return (
    <button data-row={row.id} className={rowClass("sub-row", change, selected)} aria-pressed={selected} disabled={change === "deleted"} onClick={() => select(row.id)}>
      <span className={`tile ${accountTone(row.tone)}`}>{row.letter}</span>
      <span className="sub-row__name">
        {row.name}
        {row.anv && <span className="pill pill--anv sub-row__anv">ANV</span>}
      </span>
      <span className="add-doc__hint">{row.interval}</span>
      {row.change && <span className="chip chip--miss">{row.change}</span>}
      <span className="sub-row__next">{change ? text[change] : row.next}</span>
      <span className="year-row__amount sub-row__amount">{row.amount}</span>
    </button>
  );
}

/** An ended subscription; one resumed or deleted during this visit stays here, grayed, marked. */
function EndedRow({ shown: { row, change }, selected }: { shown: ShownEnded; selected: boolean }) {
  const text = useT().pages.subscriptions;
  return (
    <div className={rowClass("sub-row sub-row--ended", change, selected)}>
      <button data-row={row.id} className="sub-row__open" aria-label={row.name} disabled={change === "deleted"} onClick={() => select(row.id)} />
      <span className={`tile ${accountTone(row.tone)}`}>{row.letter}</span>
      <span className="sub-row__name">{row.name}</span>
      <span className="add-doc__hint">{row.interval}</span>
      <span className="add-doc__hint sub-row__next">{row.ended}</span>
      {/* One cell for the button and the mark, so the slot keeps its width and a second click lands on the mark. */}
      <span className="sub-row__slot">
        <button className={`btn btn--small sub-row__resume${change ? " sub-row__slot-off" : ""}`} disabled={!!change} aria-hidden={!!change} onClick={() => resumeSubscription(row.id)}>
          {text.resume}
        </button>
        <span className={`sub-row__state${change ? "" : " sub-row__slot-off"}`} aria-hidden={!change}>
          {text[change ?? "resumed"]}
        </span>
      </span>
    </div>
  );
}

/** The order rows had when the page opened (or the search or category changed), for the search and the category
 *  they were placed under, last merged with `data`. */
interface Kept {
  filter: string;
  category: string | null;
  data: SubscriptionsView;
  placement: Placement;
}

/** Subscriptions by next charge, the ended ones folded at the bottom, and the panel of the one the route names.
 *  Rows keep their places while the page is open: one ended or resumed meanwhile stays, marked, until the next visit. */
export function SubscriptionsPage({ selected = null }: { selected?: string | null }) {
  const filter = useStore((s) => s.filter);
  const category = useStore((s) => s.subsCategory);
  const { data, isPlaceholderData } = useSubscriptions(filter, category);
  const [kept, setKept] = useState<Kept | null>(null);
  if (data && !isPlaceholderData && kept?.data !== data) {
    const same = kept?.filter === filter && kept.category === category;
    setKept({ filter, category, data, placement: same ? merge(kept.placement, data) : place(data) });
  }
  const endedOpen = useStore((s) => s.endedOpen);
  const setEndedOpen = useStore((s) => s.setEndedOpen);
  const text = useT().pages.subscriptions;
  const closeTitle = useT().subscriptions.panel.close;
  usePageKeys(selected ? [{ id: "subscription:deselect", title: closeTitle, defaultBinding: LEAVE_KEY, skipInText: true, run: () => select(null) }] : []);
  // A selected ended subscription shows its row beside its panel.
  const selectedEnded = !!selected && !!data?.ended.some((row) => row.id === selected);
  useEffect(() => {
    if (selectedEnded) setEndedOpen(true);
  }, [selectedEnded, setEndedOpen]);
  if (!data || !kept) return null;
  if (data.empty)
    return (
      <EmptyPage title={text.emptyTitle} text={text.emptyText}>
        <button className="btn btn--primary" onClick={newSubscription}>
          {text.new}
        </button>
      </EmptyPage>
    );
  const view = shown(kept.placement, data);
  const nothingShown = view.groups.length === 0 && view.ended.length === 0;
  return (
    <div className="subs">
      <div className="page-scroll scroller">
        <Overview overview={data.overview} />
        {nothingShown && <p className="subs__none">{text.noMatch(filter)}</p>}
        {view.groups.map((group) => (
          <section key={group.label} aria-label={group.label}>
            <div className="line-head">
              <span className="line-head__label">{group.label}</span>
              <span className="line-head__count">{group.total}</span>
            </div>
            {group.rows.map((shownRow) => (
              <ActiveRow key={shownRow.row.id} shown={shownRow} selected={selected === shownRow.row.id} />
            ))}
          </section>
        ))}
        {(view.ended.length > 0 || data.ended.length > 0) && (
          <section aria-label={text.ended}>
            <div className="line-head">
              <button className="link-btn sub-ended__toggle" aria-expanded={endedOpen} onClick={() => setEndedOpen(!endedOpen)}>
                {endedOpen ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                {text.endedToggle(data.ended.length)}
              </button>
              <span className="line-head__count">{text.endedNote}</span>
            </div>
            {endedOpen && view.ended.map((shownRow) => <EndedRow key={shownRow.row.id} shown={shownRow} selected={selected === shownRow.row.id} />)}
          </section>
        )}
      </div>
      {selected && <SubscriptionPanel id={selected} onClose={() => select(null)} />}
    </div>
  );
}

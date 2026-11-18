import { useEffect } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import { usePageKeys } from "../commands/pageKeys";
import { accountTone } from "../lib/accountTone";
import { useSubscriptions } from "../queries/subscriptions";
import { useStore } from "../state/store";
import { newSubscription, resumeSubscription } from "../subscriptions/flow";
import { SubscriptionPanel } from "../subscriptions/SubscriptionPanel";
import { EmptyPage } from "./EmptyPage";
import { useT } from "../i18n";

/** Shows a subscription's panel, or none; a choice within the page, so history, filter and scroll stay. */
const select = (subscriptionId: string | null) => useStore.getState().replaceRoute(subscriptionId ? { page: "subscriptions", subscriptionId } : { page: "subscriptions" });

/** Subscriptions by next charge, the ended ones folded at the bottom, and the panel of the one the route names. */
export function SubscriptionsPage({ selected = null }: { selected?: string | null }) {
  const filter = useStore((s) => s.filter);
  const { data } = useSubscriptions(filter);
  const endedOpen = useStore((s) => s.endedOpen);
  const setEndedOpen = useStore((s) => s.setEndedOpen);
  const text = useT().pages.subscriptions;
  usePageKeys(selected ? { escape: () => select(null) } : {});
  // A selected ended subscription shows its row beside its panel.
  const selectedEnded = !!selected && !!data?.ended.some((row) => row.id === selected);
  useEffect(() => {
    if (selectedEnded) setEndedOpen(true);
  }, [selectedEnded, setEndedOpen]);
  if (!data) return null;
  if (data.empty)
    return (
      <EmptyPage title={text.emptyTitle} text={text.emptyText}>
        <button className="btn btn--primary" onClick={newSubscription}>
          {text.new}
        </button>
      </EmptyPage>
    );
  const nothingShown = data.groups.length === 0 && data.ended.length === 0;
  return (
    <div className="subs">
      <div className="page-scroll">
        <div className="subs__summary add-doc__hint">{data.summary}</div>
        {nothingShown && <p className="subs__none">{text.noMatch(filter)}</p>}
        {data.groups.map((group) => (
          <section key={group.label} aria-label={group.label}>
            <div className="line-head">
              <span className="line-head__label">{group.label}</span>
              <span className="line-head__count">{group.total}</span>
            </div>
            {group.rows.map((row) => (
              <button key={row.id} data-row={row.id} className={selected === row.id ? "sub-row sub-row--selected" : "sub-row"} aria-pressed={selected === row.id} onClick={() => select(row.id)}>
                <span className={`tile ${accountTone(row.tone)}`}>{row.letter}</span>
                <span className="sub-row__name">
                  {row.name}
                  {row.anv && <span className="pill pill--anv sub-row__anv">ANV</span>}
                </span>
                <span className="add-doc__hint">{row.interval}</span>
                {row.change && <span className="chip chip--miss">{row.change}</span>}
                <span className="sub-row__next">{row.next}</span>
                <span className="year-row__amount sub-row__amount">{row.amount}</span>
              </button>
            ))}
          </section>
        ))}
        {data.ended.length > 0 && (
          <section aria-label={text.ended}>
            <div className="line-head">
              <button className="link-btn sub-ended__toggle" aria-expanded={endedOpen} onClick={() => setEndedOpen(!endedOpen)}>
                {endedOpen ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                {text.endedToggle(data.ended.length)}
              </button>
              <span className="line-head__count">{text.endedNote}</span>
            </div>
            {endedOpen &&
              data.ended.map((row) => (
                <div key={row.id} className={selected === row.id ? "sub-row sub-row--ended sub-row--selected" : "sub-row sub-row--ended"}>
                  <button data-row={row.id} className="sub-row__open" aria-label={row.name} onClick={() => select(row.id)} />
                  <span className={`tile ${accountTone(row.tone)}`}>{row.letter}</span>
                  <span className="sub-row__name">{row.name}</span>
                  <span className="add-doc__hint">{row.interval}</span>
                  <span className="add-doc__hint sub-row__next">{row.ended}</span>
                  <button className="btn btn--small sub-row__resume" onClick={() => resumeSubscription(row.id)}>
                    {text.resume}
                  </button>
                </div>
              ))}
          </section>
        )}
      </div>
      {selected && <SubscriptionPanel id={selected} onClose={() => select(null)} />}
    </div>
  );
}

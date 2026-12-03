import { useEffect } from "react";
import type { MonthBar, SubscriptionsOverview } from "../api";
import { useStore } from "../state/store";
import { useT } from "../i18n";

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="subs-stat">
      <span className="subs-stat__label">{label}</span>
      <span className="subs-stat__value">{value}</span>
    </div>
  );
}

/** One month's bar, as tall as its share of the highest month's charges. */
function ChartMonth({ month, top }: { month: MonthBar; top: number }) {
  const height = (Math.max(0, month.cents) / top) * 100;
  return (
    <div role="listitem" aria-label={`${month.label}: ${month.amount}`} className={`subs-chart__month${month.current ? " subs-chart__month--current" : ""}`}>
      <div className="subs-chart__track">
        <div className="subs-chart__bar" style={{ height: `${height}%` }}>
          <span className="subs-chart__amount">{month.amount}</span>
        </div>
      </div>
      <span className="subs-chart__label">{month.label}</span>
    </div>
  );
}

/** The figures, the monthly charge bars and the category chips above the list (ADR 0113). */
export function Overview({ overview }: { overview: SubscriptionsOverview }) {
  const text = useT().pages.subscriptions;
  const category = useStore((s) => s.subsCategory);
  const setCategory = useStore((s) => s.setSubsCategory);
  // A category whose last active subscription ended has no chip left to switch back from it.
  const gone = category !== null && !overview.categories.some((c) => c.key === category);
  useEffect(() => {
    if (gone) setCategory(null);
  }, [gone, setCategory]);
  const top = Math.max(1, ...overview.months.map((m) => m.cents));
  return (
    <section className="subs-overview" aria-label={text.overview}>
      <div className="subs-stats">
        <Stat label={text.active} value={String(overview.active)} />
        <Stat label={text.perMonth} value={overview.monthly} />
        <Stat label={text.perYear} value={overview.yearly} />
        <Stat label={text.charged} value={overview.charged} />
      </div>
      <div className="subs-chart" role="list" aria-label={text.byMonth}>
        {overview.months.map((month, i) => (
          <ChartMonth key={i} month={month} top={top} />
        ))}
      </div>
      {overview.categories.length > 0 && (
        <div className="subs-cats" role="group" aria-label={text.categories}>
          <button className="subs-cat" aria-pressed={category === null} onClick={() => setCategory(null)}>
            {text.allCategories}
          </button>
          {overview.categories.map((c) => (
            <button key={c.key} className="subs-cat" aria-pressed={category === c.key} onClick={() => setCategory(c.key)}>
              {c.label}
              <span className="subs-cat__amount">{c.monthly}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

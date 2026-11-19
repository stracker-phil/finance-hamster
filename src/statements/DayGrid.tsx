import { memo, type CSSProperties, type MouseEvent } from "react";
import type { DayCover, MonthHead } from "../api";

/** The shades of a done day, by line count (`DayCover.level`). */
export const DONE_LEVELS = [0, 1, 2, 3];

/** The month (1 to 12) of a `YYYY-MM-DD` date. */
const monthOf = (date: string) => Number(date.slice(5, 7));

const dayUnder = (e: MouseEvent) => (e.target instanceof Element ? e.target.closest<HTMLElement>("[data-date]") : null);

function dayClasses(d: DayCover, today: string, month: number | null) {
  const classes = ["day", `day--${d.state}`];
  if (d.state === "done") classes.push(`day--l${d.level}`);
  if (d.date === today) classes.push("day--today");
  if (month !== null && monthOf(d.date) !== month) classes.push("day--dim");
  return classes.join(" ");
}

interface GridProps {
  days: DayCover[];
  lead: number;
  weeks: number;
  today: string;
  /** The month to bring forward; the other days fade. */
  month: number | null;
  onMonth: (month: number | null) => void;
  onDay: (date: string) => void;
}

/** One column per week, Monday on top (ADR 0074). */
export const DayGrid = memo(function DayGrid({ days, lead, weeks, today, month, onMonth, onDay }: GridProps) {
  return (
    <div
      className="days"
      style={{ "--weeks": weeks } as CSSProperties}
      onMouseOver={(e) => {
        const day = dayUnder(e);
        onMonth(day ? monthOf(day.dataset.date ?? "") : null);
      }}
      onMouseLeave={() => onMonth(null)}
      onClick={(e) => {
        const day = dayUnder(e);
        if (day?.dataset.lines) onDay(day.dataset.date ?? "");
      }}
    >
      {Array.from({ length: lead }, (_, i) => (
        <span key={`lead-${i}`} className="day day--outside" aria-hidden="true" />
      ))}
      {days.map((d) => {
        const shown = d.state !== "outside";
        const lines = (d.state === "done" && d.level > 0) || d.state === "waiting";
        return <span key={d.date} className={dayClasses(d, today, month)} data-date={shown ? d.date : undefined} data-lines={lines || undefined} title={shown ? d.tip : undefined} />;
      })}
    </div>
  );
});

/** The month labels, each centered over the week columns from its first day to the next month's; hovering one
 *  brings its days forward. */
export function DayGridHead({ months, weeks, onMonth }: { months: MonthHead[]; weeks: number; onMonth: (month: number | null) => void }) {
  return (
    <div className="days days--head" style={{ "--weeks": weeks } as CSSProperties} onMouseLeave={() => onMonth(null)}>
      {months.map((m, i) => (
        <span
          key={m.column}
          className={m.january ? "days__month days__month--jan" : "days__month"}
          style={{ gridColumn: `${m.column + 1} / ${(months[i + 1]?.column ?? weeks) + 1}` }}
          onMouseEnter={() => onMonth(i + 1)}
        >
          {m.label}
        </span>
      ))}
    </div>
  );
}

import { useEffect, useRef, useState } from "react";
import { Paperclip } from "lucide-react";
import type { LineStatus, LineView } from "../api";
import { ChangeLineSheet } from "../statements/ChangeLineSheet";
import { useAccountLines } from "../queries/statements";
import { useStore } from "../state/store";
import { EmptyPage } from "./EmptyPage";
import { useT } from "../i18n";

/** Lines that don't count: ignored, transfers, and those still waiting for Review. */
const MUTED: LineStatus[] = ["ignored", "transfer", "review"];

/** One account's lines, or every account's, grouped by statement, newest first. */
export function AccountPage({ accountId, statementId, lineId, edit }: { accountId: string | null; statementId?: string; lineId?: string; edit?: boolean }) {
  const filter = useStore((s) => s.filter);
  const lineFilter = useStore((s) => s.lineFilter);
  const { data, error } = useAccountLines(accountId, filter, lineFilter);
  const narrowed = filter.trim() !== "" || lineFilter.open || lineFilter.conditions.length > 0;
  const navigate = useStore((s) => s.navigate);
  const [changing, setChanging] = useState<LineView | null>(null);
  const text = useT().pages.account;
  const loaded = data !== undefined;
  // Opened from a statement: its lines come into view once they're there; Back keeps where it was left.
  useEffect(() => {
    if (loaded && statementId && useStore.getState().scroll === 0) document.getElementById(`statement-${statementId}`)?.scrollIntoView?.({ block: "start" });
  }, [loaded, statementId]);
  // A transfer between own accounts is decided by the app; a line still waiting goes to Review, of this account and
  // this filter only.
  const open = (line: LineView) =>
    line.status === "review"
      ? navigate({ page: "review", lineId: line.id, accountId: accountId ?? undefined, batch: narrowed ? { query: filter, lineFilter } : undefined })
      : setChanging(line);
  // Opened for one line (Show bank line, Edit bank line): it comes to the middle and flashes once.
  const shown = useRef<string | null>(null);
  useEffect(() => {
    if (!data || !lineId || shown.current === lineId) return;
    const row = document.querySelector<HTMLElement>(`[data-row="${CSS.escape(lineId)}"]`);
    if (!row) return;
    shown.current = lineId;
    row.scrollIntoView?.({ block: "center" });
    row.setAttribute("data-flash", "");
    row.addEventListener("animationend", () => row.removeAttribute("data-flash"), { once: true });
    const line = edit ? data.groups.flatMap((g) => g.lines).find((l) => l.id === lineId) : undefined;
    if (line) setChanging(line);
  }, [data, lineId, edit]);
  if (error) return <EmptyPage title={text.missingTitle} text={text.missingText} />;
  if (data && data.groups.length === 0) return narrowed ? <EmptyPage title={text.noMatchTitle} text={text.noMatchText} /> : <EmptyPage title={text.emptyTitle} text={text.emptyText} />;
  return (
    <div className="page-scroll scroller">
      {data?.summary && (
        <div className="line-summary" role="status">
          <span>{data.summary.count}</span>
          {data.summary.credits && (
            <span>
              {text.incoming} <span className="line-summary__amount">{data.summary.credits}</span>
            </span>
          )}
          {data.summary.debits && (
            <span>
              {text.outgoing} <span className="line-summary__amount">{data.summary.debits}</span>
            </span>
          )}
          <span className="line-summary__total">
            {text.total} <span className="line-summary__amount">{data.summary.total}</span>
          </span>
        </div>
      )}
      {data?.groups.map((group) => (
        <section key={group.id} id={`statement-${group.id}`} aria-label={group.label}>
          <div className="line-head">
            <button type="button" className="link-btn line-head__label" title={text.openStatement} onClick={() => navigate({ page: "statement", statementId: group.id })}>
              {group.label}
            </button>
            <span>{group.range}</span>
            <span className="line-head__ok">{text.balanceChecked}</span>
            <span className="line-head__count">{group.count}</span>
          </div>
          {group.lines.map((line) => (
            <button
              key={line.id}
              type="button"
              data-row={line.id}
              className={MUTED.includes(line.status) ? "line-row line-row--muted" : "line-row"}
              disabled={line.status === "transfer"}
              aria-label={text.change(line.title)}
              onClick={() => open(line)}
            >
              <span className="line-row__date">{line.date}</span>
              <span className="line-row__title">{line.title}</span>
              {line.status === "anv" && <span className="chip chip--anv">ANV</span>}
              {line.status === "subscription" && <span className="chip chip--sub">{text.subscription}</span>}
              {line.transfer && <span className="chip">{text.transfer}</span>}
              {line.note && <span className="line-row__note">{line.note}</span>}
              {line.original && <span className="line-row__fx">{line.original}</span>}
              {line.documents.length > 0 && (
                <span className="line-row__doc" title={text.linked(line.documents.map((d) => d.title).join(", "))}>
                  <Paperclip size={13} />
                </span>
              )}
              <span className={line.credit ? "line-row__amount line-row__amount--in" : "line-row__amount"}>{line.amount}</span>
            </button>
          ))}
          {group.missingBefore && (
            <div className="line-gap" role="note">
              <span className="cov-row__dot" />
              {group.missingBefore}
            </div>
          )}
        </section>
      ))}
      {changing && <ChangeLineSheet line={changing} onClose={() => setChanging(null)} />}
    </div>
  );
}

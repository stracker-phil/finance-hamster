import { ChevronRight, Upload } from "lucide-react";
import { useCallback, useState } from "react";
import { api, type AccountCoverage, type Coverage } from "../api";
import { DONE_LEVELS, DayGrid, DayGridHead } from "../statements/DayGrid";
import { showError } from "../lib/undoToast";
import { useCoverage } from "../queries/statements";
import { startImport } from "../statements/importFlow";
import { useStatementsYear } from "../statements/StatementsYear";
import { useStore } from "../state/store";
import { accountTone } from "../lib/accountTone";
import { EmptyPage } from "./EmptyPage";
import { useT } from "../i18n";

const STATE_CHIP: Record<AccountCoverage["state"], string> = { ok: "state-chip--ok", behind: "state-chip--warn", gap: "state-chip--warn", review: "state-chip--info" };

type Grid = Pick<Coverage, "lead" | "weeks" | "today">;

/** One account's lines on `date`, through the Account page's date filter. */
function openDay(accountId: string, date: string) {
  const { setLineFilter, navigate } = useStore.getState();
  setLineFilter({ open: false, conditions: [{ field: "date", op: "on", value: date }] });
  navigate({ page: "account", accountId });
}

function AccountRow({ account, grid, month, onMonth }: { account: AccountCoverage; grid: Grid; month: number | null; onMonth: (month: number | null) => void }) {
  const navigate = useStore((s) => s.navigate);
  const onDay = useCallback((date: string) => openDay(account.id, date), [account.id]);
  const tone = accountTone(account.tone);
  const text = useT().pages.statements;
  return (
    <div className="cov-row">
      <button data-row={account.id} className="cov-row__open" onClick={() => navigate({ page: "account", accountId: account.id })} aria-label={text.open(account.name)} />
      <div className="cov-row__main">
        <div className="cov-row__name">
          <span className={`tile ${tone}`}>{account.letter}</span>
          <div>
            <div>{account.name}</div>
            <div className="cov-row__last">{account.last}</div>
          </div>
        </div>
        <div className="cov-row__days">
          <DayGrid days={account.days} lead={grid.lead} weeks={grid.weeks} today={grid.today} month={month} onMonth={onMonth} onDay={onDay} />
        </div>
        <div className="cov-row__state">
          <span className={`state-chip ${STATE_CHIP[account.state]}`}>{account.stateLabel}</span>
          <ChevronRight size={14} />
        </div>
      </div>
      {account.note && (
        <div className="cov-row__note">
          <span className="cov-row__dot" />
          {account.note}
        </div>
      )}
    </div>
  );
}

/** Coverage per account, day by day over the year in the toolbar; hovering a month brings its days forward in
 *  every row. */
export function StatementsPage({ year }: { year?: number }) {
  const filter = useStore((s) => s.filter);
  const { data } = useCoverage(filter, useStatementsYear(year));
  const navigate = useStore((s) => s.navigate);
  const text = useT().pages.statements;
  const [month, setMonth] = useState<number | null>(null);
  if (data && data.accounts.length === 0)
    return (
      <EmptyPage title={text.emptyTitle} text={text.emptyText}>
        <button className="btn btn--primary" onClick={() => void api.settingsShow("accounts").catch(showError)}>
          {text.openAccounts}
        </button>
      </EmptyPage>
    );
  const toReview = data?.toReview ?? 0;
  return (
    <div className="page-scroll">
      <div className="statements">
        {toReview > 0 && (
          <div className="review-banner">
            <span>{text.waiting(toReview)}</span>
            <button className="btn btn--small btn--primary" onClick={() => navigate({ page: "review" })}>
              {text.startReview}
            </button>
          </div>
        )}
        <div className="dropline">
          <Upload size={18} />
          <span>{text.drop}</span>
          <button className="btn btn--small" onClick={startImport}>
            {text.import}
          </button>
        </div>
        <div className="cov-head">
          <span className="cov-head__lead" />
          <div className="cov-row__days">{data && <DayGridHead months={data.months} weeks={data.weeks} onMonth={setMonth} />}</div>
          <span className="cov-head__tail" />
        </div>
        {data?.accounts.map((account) => <AccountRow key={account.id} account={account} grid={data} month={month} onMonth={setMonth} />)}
        {(data?.accounts.length ?? 0) > 1 && (
          <button type="button" className="link-btn cov-all" onClick={() => navigate({ page: "account", accountId: null })}>
            {text.allTransactions}
            <ChevronRight size={13} />
          </button>
        )}
        <div className="cov-legend">
          <span>
            {text.done}, {text.fewer}
            <span className="cov-legend__scale">
              {DONE_LEVELS.map((level) => (
                <span key={level} className={`day day--done day--l${level}`} />
              ))}
            </span>
            {text.more}
          </span>
          <span>
            <span className="day day--waiting" />
            {text.toReview}
          </span>
          <span>
            <span className="day day--missing" />
            {text.missing}
          </span>
          <span>
            <span className="day day--pending" />
            {text.pending}
          </span>
          <span className="cov-legend__note">{text.legendNote}</span>
        </div>
      </div>
    </div>
  );
}

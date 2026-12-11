import { useEffect, useRef, useState } from "react";
import { Check } from "lucide-react";
import { api, toAppError, type Action, type ReviewAccount, type ReviewLine } from "../api";
import { PopUpButton } from "@burrow/ui";
import { usePageKeys } from "../commands/pageKeys";
import { useReviewQueue } from "../queries/review";
import { CONFIRM_KEY, lineChoices, planChoices, SKIP_KEY, type Choice } from "../review/choices";
import { decideError, decideLine } from "../review/decide";
import { NEW_SUBSCRIPTION, ReviewCard } from "../review/ReviewCard";
import type { ReviewBatch, Route } from "../state/route";
import { useStore } from "../state/store";
import { useT } from "../i18n";
import { changePlan, newSubscriptionFrom } from "../subscriptions/flow";
import { undoToast } from "../lib/undoToast";

/** Leaves the finished Review for `to` in its place, so Back skips the empty page; Back itself when it came from there. */
function finish(to: Route) {
  const { back, goBack, replaceRoute } = useStore.getState();
  if (back.at(-1)?.route.page === to.page) goBack();
  else replaceRoute(to, { top: true });
}

/** Shows `lineId` in place of the current line: a choice within the page, so Back and a return find it again. */
const show = (lineId: string, accountId?: string, batch?: ReviewBatch) => useStore.getState().replaceRoute({ page: "review", lineId, accountId, batch });

/** Reviews only `accountId`'s lines, or every account's without one, from its first waiting line. */
const chooseAccount = (accountId?: string) => useStore.getState().replaceRoute({ page: "review", accountId });

/** Done with the chosen account or batch, or with all; `elsewhere` lines outside them still wait. */
function AllReviewed({ decided, rules, account, batched, elsewhere }: { decided: number; rules: number; account?: string; batched: boolean; elsewhere: number }) {
  const text = useT().pages.review;
  const line = decided === 0 ? text.noneWaiting : text.decided(decided, rules);
  const more = elsewhere > 0;
  return (
    <div className="empty-page">
      <span className="review-done__tile">
        <Check size={22} strokeWidth={2.6} />
      </span>
      <div className="empty-page__title">{batched ? text.allFilteredReviewed : account ? text.allReviewedIn(account) : text.allReviewed}</div>
      <div>{line}</div>
      <div className="review-done__actions">
        <button className="btn" onClick={() => finish({ page: "statements" })}>
          {text.backToStatements}
        </button>
        <button className={more ? "btn" : "btn btn--primary"} onClick={() => finish({ page: "today" })}>
          {text.backToToday}
        </button>
        {more && (
          <button className="btn btn--primary" onClick={() => chooseAccount()}>
            {batched ? text.reviewRest(elsewhere) : text.reviewAll(elsewhere)}
          </button>
        )}
      </div>
    </div>
  );
}

const ALL = "";

function AccountChoice({ accountId, accounts }: { accountId?: string; accounts: ReviewAccount[] }) {
  const text = useT().pages.review;
  const options = [{ value: ALL, label: text.allAccounts }, ...accounts.map((a) => ({ value: a.id, label: a.name }))];
  return <PopUpButton aria-label={text.account} className="review__account" value={accountId ?? ALL} options={options} onChange={(id) => chooseAccount(id || undefined)} />;
}

/** One waiting line at a time: the route's, else the one at the place of the line just decided. */
export function ReviewPage({ lineId, accountId, batch }: { lineId?: string; accountId?: string; batch?: ReviewBatch }) {
  const { data } = useReviewQueue(accountId, batch);
  /** Where the current line stood, for when it leaves the queue. */
  const lastIndex = useRef(0);
  const [picks, setPicks] = useState<Record<string, string>>({});
  const [items, setItems] = useState<Record<string, string>>({});
  const [always, setAlways] = useState<Record<string, boolean>>({});
  const [subscriptions, setSubscriptions] = useState<Record<string, string>>({});
  const [terms, setTerms] = useState<Record<string, string>>({});
  /** Lines answered "No, not this subscription": asked like any other. */
  const [notThis, setNotThis] = useState<Record<string, true>>({});
  const [session, setSession] = useState({ decided: 0, rules: 0 });
  /** The refusal of one line's decision; another line's card never shows it. */
  const [failure, setFailure] = useState<{ lineId: string; message: string } | null>(null);
  const [busy, setBusy] = useState(false);
  /** Lines decided but still in the queue until it is read again: a second Return must not decide them twice. */
  const sent = useRef(new Set<string>());
  const itemSelect = useRef<HTMLButtonElement>(null);
  const text = useT().pages.review;
  const keyTitles = useT().settings.shortcuts;
  const lines = data?.lines ?? [];
  const found = lines.findIndex((l) => l.id === lineId);
  const index = found >= 0 ? found : Math.min(lastIndex.current, Math.max(lines.length - 1, 0));
  const line = lines[index] as ReviewLine | undefined;
  useEffect(() => {
    lastIndex.current = index;
    if (line && line.id !== lineId) show(line.id, accountId, batch);
  }, [index, line, lineId, accountId, batch]);
  const current: ReviewLine | undefined = line && notThis[line.id] ? { ...line, planChanged: null } : line;
  const error = failure && failure.lineId === current?.id ? failure.message : null;
  useEffect(() => {
    sent.current.clear();
  }, [data]);

  const itemOf = (line: ReviewLine) => items[line.id] ?? line.itemKey ?? "";

  const alwaysOn = current ? (always[current.id] ?? false) : false;
  const pickedSubscription = current ? (subscriptions[current.id] ?? NEW_SUBSCRIPTION) : NEW_SUBSCRIPTION;
  /** The owner's selected text, sent only when it differs from the line's key. */
  const chosenTerm = current ? (terms[current.id] ?? null) : null;
  const term = current ? (chosenTerm ?? current.key) : "";

  const sendDecision = (action: Action, subscriptionId: string | null) => {
    if (!current || busy || sent.current.has(current.id)) return;
    const decided = current.id;
    const rule = alwaysOn && (data?.actions.find((a) => a.action === action)?.makesRule ?? false);
    setBusy(true);
    setFailure(null);
    decideLine({ lineId: current.id, action, itemKey: itemOf(current) || null, subscriptionId, always: alwaysOn, term: chosenTerm })
      .then((label) => {
        sent.current.add(decided);
        setSession((s) => ({ decided: s.decided + 1, rules: s.rules + (rule ? 1 : 0) }));
        undoToast(label);
      })
      .catch((e: unknown) => {
        const failure = decideError(e);
        setFailure({ lineId: decided, message: failure.message });
        if (failure.field === "review.item") itemSelect.current?.focus();
      })
      .finally(() => setBusy(false));
  };

  const updatePlan = (line: ReviewLine) => {
    const plan = line.planChanged;
    if (!plan) return;
    api
      .subscriptionDetail(plan.subscriptionId)
      .then((detail) => changePlan(detail, line))
      .catch((e: unknown) => setFailure({ lineId: line.id, message: toAppError(e).message }));
  };

  const choices = (line: ReviewLine): Choice[] => {
    const runs = {
      decide: sendDecision,
      updatePlan: () => updatePlan(line),
      setUp: () => newSubscriptionFrom(line, chosenTerm),
      notThis: () => {
        setNotThis((m) => ({ ...m, [line.id]: true }));
        setPicks(({ [line.id]: _, ...rest }) => rest);
      },
    };
    if (line.planChanged) return planChoices(line.planChanged, runs);
    return lineChoices(
      line,
      data?.actions ?? [],
      {
        itemKey: itemOf(line) || null,
        itemLabel: data?.items.find((i) => i.key === itemOf(line))?.label,
        linked: data?.subscriptions.find((s) => s.id === pickedSubscription),
        ruleTerm: alwaysOn ? term : null,
      },
      runs,
    );
  };
  const shown = current ? choices(current) : [];
  const picked = current ? (picks[current.id] ?? shown.find((c) => c.suggested)?.key ?? null) : null;
  const chosen = shown.find((c) => c.key === picked);

  const pick = (key: string) => {
    if (!current) return;
    setFailure(null);
    setPicks((m) => ({ ...m, [current.id]: key }));
  };
  const confirm = () => {
    if (chosen && !chosen.blocked && !busy) chosen.run();
  };
  const skip = () => {
    if (lines.length > 0) show(lines[(index + 1) % lines.length].id, accountId, batch);
  };
  const previous = () => {
    if (index > 0) show(lines[index - 1].id, accountId, batch);
  };

  usePageKeys(
    [
      ...shown.map((c) => ({ id: `review:pick:${c.key}`, title: c.label, defaultBinding: c.key, run: () => pick(c.key) })),
      { id: "review:confirm", title: keyTitles.confirm, defaultBinding: CONFIRM_KEY, run: confirm },
      { id: "review:skip", title: keyTitles.skip, defaultBinding: SKIP_KEY, run: skip },
    ],
    { id: "review", label: keyTitles.reviewPage, isActive: () => useStore.getState().route.page === "review" },
  );

  if (!data) return null;
  const accountName = data.accounts.find((a) => a.id === accountId)?.name;
  const pickable = data.accounts.length > 1 || accountId !== undefined;
  if (!current) return <AllReviewed decided={session.decided} rules={session.rules} account={accountName} batched={batch !== undefined} elsewhere={data.elsewhere} />;
  const total = session.decided + lines.length;
  return (
    <div className="page-scroll scroller review">
      <div className="review__progress" role="progressbar" aria-label={text.reviewed} aria-valuenow={session.decided} aria-valuemax={total}>
        <div className="review__bar" style={{ width: `${(session.decided / total) * 100}%` }} />
      </div>
      <div className="review__column">
        <div className="review__count">
          {pickable && <AccountChoice accountId={accountId} accounts={data.accounts} />}
          <span>{batch ? text.countFiltered(lines.length) : text.count(lines.length)}</span>
          {batch && (
            <button type="button" className="link-btn" onClick={() => show(current.id, accountId)}>
              {text.showAllWaiting}
            </button>
          )}
        </div>
        <ReviewCard
          line={current}
          choices={shown}
          picked={picked}
          items={data.items}
          subscriptions={data.subscriptions}
          item={itemOf(current)}
          itemChosen={current.id in items}
          subscription={pickedSubscription}
          always={alwaysOn}
          term={term}
          error={error}
          busy={busy}
          itemSelect={itemSelect}
          onPick={pick}
          onConfirm={confirm}
          onItem={(key) => setItems((m) => ({ ...m, [current.id]: key }))}
          onSubscription={(id) => setSubscriptions((m) => ({ ...m, [current.id]: id }))}
          onAlways={(on) => setAlways((m) => ({ ...m, [current.id]: on }))}
          onTerm={(text) => {
            setFailure(null);
            setTerms(({ [current.id]: _, ...rest }) => (text === null || text.toUpperCase() === current.key ? rest : { ...rest, [current.id]: text.toUpperCase() }));
          }}
        />
        <div className="review__nav">
          <button className="link-btn" onClick={previous} disabled={index === 0}>
            {text.previous}
          </button>
          <span className="review__keys">
            {shown.map((c) => (
              <span key={c.key} className="keycap">
                {c.key}
              </span>
            ))}{" "}
            {text.pick} · <span className="keycap">↩</span> {text.confirm} · <span className="keycap">{SKIP_KEY}</span> {text.skipKey}
          </span>
          <button className="link-btn" onClick={skip} disabled={lines.length < 2}>
            {text.skip}
          </button>
        </div>
      </div>
    </div>
  );
}

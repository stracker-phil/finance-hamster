import { useId, useState } from "react";
import type { Action, LineView } from "../api";
import { Modal } from "../components/Modal";
import { PopUpButton, SegmentedControl } from "@burrow/ui";
import { useT } from "../i18n";
import { FieldError } from "../lib/fieldSave";
import { undoToast } from "../lib/undoToast";
import { useLineDetails, useReviewQueue } from "../queries/review";
import { accountTone } from "../lib/accountTone";
import { decideError, decideLine } from "../review/decide";
import { segmentsOf } from "../lib/segments";
import { useStore } from "../state/store";
import { useOneAtATime } from "../lib/oneAtATime";

/** The line as Review shows it: account and day, title and amount, and the booking text, all selectable. */
function LineFacts({ line }: { line: LineView }) {
  const { data } = useLineDetails(line.id);
  return (
    <div className="change-line__facts">
      <div className="review-card__account">
        {data && <span className={`tile tile--small ${accountTone(data.accountTone)}`}>{data.accountLetter}</span>}
        {data ? `${data.accountName} · ${data.date}` : line.date}
      </div>
      <div className="change-line__head">
        <span className="change-line__title">{line.title}</span>
        <span className="change-line__amount">
          {line.amount}
          {line.original && <span className="add-doc__hint">{line.original}</span>}
        </span>
      </div>
      {data && <pre className="review-card__raw">{data.raw}</pre>}
    </div>
  );
}

/** Decides an already decided line again: ANV with its item, a subscription, or Ignore. */
export function ChangeLineSheet({ line, onClose }: { line: LineView; onClose: () => void }) {
  const id = useId();
  const { data } = useReviewQueue();
  const { pages, review } = useT();
  const text = pages.account;
  const { card } = review;
  const [action, setAction] = useState<Action>(line.action);
  const [itemKey, setItemKey] = useState(line.itemKey);
  const [subscriptionId, setSubscriptionId] = useState(line.subscriptionId);
  const items = data?.items ?? [];
  const subscriptions = data?.subscriptions ?? [];
  const actions = data?.actions ?? [];
  // Saving the line as it is would only turn a rule's decision into one by hand.
  const detailChanged = (action === "anv" && itemKey !== line.itemKey) || (action === "subscription" && subscriptionId !== line.subscriptionId);
  const changed = line.status === "review" || action !== line.action || detailChanged;
  // Rust says what is missing; it shows under the choice, as in Review.
  const [error, setError] = useState<string | undefined>();
  const openDocument = (documentId: string) => {
    onClose();
    useStore.getState().navigate({ page: "document", documentId, year: null });
  };
  const once = useOneAtATime();
  const save = () => {
    once(() =>
      decideLine({ lineId: line.id, action, itemKey: action === "anv" ? itemKey : null, subscriptionId: action === "subscription" ? subscriptionId : null, always: false, term: null })
        .then((label) => {
          undoToast(label);
          onClose();
        })
        .catch((e: unknown) => setError(decideError(e).message)),
    );
  };
  return (
    <Modal labelledBy={id} className="sheet--narrow change-line" onClose={onClose}>
      <h2 id={id}>{text.changeTitle}</h2>
      <LineFacts line={line} />
      {line.documents.map((doc) => (
        <p key={doc.id} className="change-line__doc">
          {text.document}:{" "}
          <button type="button" className="link-btn" onClick={() => openDocument(doc.id)}>
            {doc.title}
          </button>
        </p>
      ))}
      <SegmentedControl label={text.changeTitle} {...segmentsOf(actions.map((a) => ({ value: a.action, label: a.label })))} value={action}
        onChange={(next) => {
          setAction(next);
          setError(undefined);
        }}
      />
      <div className="change-line__detail">
        {action === "anv" && (
          <PopUpButton
            aria-label={text.item}
            value={itemKey ?? ""}
            options={[{ value: "", label: card.chooseItem }, ...items.map((i) => ({ value: i.key, label: i.label }))]}
            onChange={(key) => setItemKey(key || null)}
          />
        )}
        {action === "subscription" && (
          <PopUpButton
            aria-label={text.chooseSubscription}
            value={subscriptionId ?? ""}
            options={[{ value: "", label: text.chooseSubscription }, ...subscriptions.map((s) => ({ value: s.id, label: s.name }))]}
            onChange={(sub) => setSubscriptionId(sub || null)}
          />
        )}
      </div>
      <FieldError message={error} />
      <p className="add-doc__hint">{text.changeHint}</p>
      <div className="actions">
        <button type="button" className="btn" onClick={onClose}>
          {text.cancel}
        </button>
        <button type="button" className="btn btn--primary" disabled={!changed} onClick={save}>
          {text.save}
        </button>
      </div>
    </Modal>
  );
}

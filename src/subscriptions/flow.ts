import { api, type ReviewLine, type SubscriptionDetail } from "../api";
import { showError, undoToast } from "../lib/undoToast";
import { useStore } from "../state/store";
import { t } from "../i18n";
import { confirm } from "../components/ConfirmSheet";

/** Opens the New sheet as Rust starts it; `source` is the bank line it was opened from, which the sheet shows. */
function openNew(source?: ReviewLine, term: string | null = null) {
  api
    .subscriptionNewForm(source?.id ?? null, term)
    .then((form) => useStore.getState().setSubscriptionSheet({ kind: "new", form, source }))
    .catch(showError);
}

/** Opens the New sheet, empty. */
export const newSubscription = () => openNew();

/** Opens the New sheet from a bank line; `term` is the text it should match, else the line's key. */
export const newSubscriptionFrom = (line: ReviewLine, term: string | null = null) => openNew(line, term);

export function editSubscription(detail: SubscriptionDetail) {
  useStore.getState().setSubscriptionSheet({ kind: "edit", id: detail.id, form: detail.form });
}

/** Opens Change Plan; `source` is the bank line it was opened from, whose charge and date it starts with. */
export function changePlan(detail: SubscriptionDetail, source?: ReviewLine) {
  api
    .subscriptionPlanForm(detail.id, source?.id ?? null)
    .then((form) => useStore.getState().setSubscriptionSheet({ kind: "plan", id: detail.id, name: detail.name, currentPlan: detail.currentPlan, source, form }))
    .catch(showError);
}

/** Ends the subscription today after asking; nothing is deleted. */
export async function endSubscription(id: string, name: string) {
  const text = t().subscriptions.flow;
  const confirmed = await confirm({ title: text.endTitle(name), text: text.endText, action: text.endAction });
  if (confirmed) api.subscriptionSetEnded(id, true).then(undoToast).catch(showError);
}

export function resumeSubscription(id: string) {
  api.subscriptionSetEnded(id, false).then(undoToast).catch(showError);
}

/** Deletes the subscription after asking; its charges go back to Review. */
export async function deleteSubscription(id: string, name: string) {
  const text = t().subscriptions.flow;
  const confirmed = await confirm({ title: text.deleteTitle(name), text: text.deleteText, action: text.deleteAction });
  if (!confirmed) return false;
  try {
    undoToast(await api.subscriptionDelete(id));
    return true;
  } catch (e) {
    showError(e);
    return false;
  }
}

import { api, type DocumentStep } from "../api";
import { useStore } from "../state/store";
import { t } from "../i18n";
import { showError } from "../lib/undoToast";

/** Runs one lifecycle step and says how it went. */
export function runStep(id: string, step: DocumentStep) {
  const { showToast } = useStore.getState();
  return api
    .documentStep(id, step)
    .then((label) => showToast("success", label))
    .catch(showError);
}

/** Unlocks a finished document after asking. */
export async function unlock(id: string) {
  const text = t().documents.unlock;
  const confirmed = await useStore.getState().confirm({ title: text.title, text: text.text, action: text.action });
  if (confirmed) await runStep(id, { kind: "unlock" });
}

/** Adds a standing invoice's draft for `year` after asking, so a stray click adds no copy, then opens the draft to link
 *  that year's payments. */
export async function continueNextYear(id: string, year: number) {
  const text = t().documents.standing;
  const store = useStore.getState();
  const confirmed = await store.confirm({ title: text.title(year), text: text.text(year), action: text.action(year), safe: true });
  if (!confirmed) return;
  await api
    .documentContinue(id)
    .then((continued) => {
      store.showToast("success", continued.label);
      useStore.getState().navigate({ page: "document", documentId: continued.id, year: null });
    })
    .catch(showError);
}

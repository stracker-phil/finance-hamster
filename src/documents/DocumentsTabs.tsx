import type { DocumentsTab } from "../api";
import { useT } from "../i18n";
import { SegmentedControl } from "@burrow/ui";
import { optionKeyTitles, useOptionDigits } from "../commands/pageKeys";
import { useStore } from "../state/store";

const DOCUMENTS_TABS: DocumentsTab[] = ["invoices", "statements", "payslips", "other"];

/** The kind of document Dokumente shows: the route's tab, else the one opened last. */
export function useDocumentsTab(asked?: DocumentsTab): DocumentsTab {
  const remembered = useStore((s) => s.documentsTab);
  return asked ?? remembered;
}

/** In the toolbar beside the title, like a macOS segmented control: one segment per kind of document. */
export function DocumentsTabs({ tab: asked }: { tab?: DocumentsTab }) {
  const tab = useDocumentsTab(asked);
  const text = useT().pages.documents;
  // A choice within the page: the search stays, so "Is it already here?" asks every kind.
  const choose = (next: DocumentsTab) => useStore.getState().replaceRoute({ page: "documents", tab: next }, { top: true });
  useOptionDigits(DOCUMENTS_TABS.length, (i) => choose(DOCUMENTS_TABS[i]));
  const labels = { invoices: text.invoices, statements: text.statements, payslips: text.payslips, other: text.other };
  return <SegmentedControl label={text.tabs} options={DOCUMENTS_TABS} labels={labels} titles={optionKeyTitles(DOCUMENTS_TABS, labels)} value={tab} onChange={choose} />;
}

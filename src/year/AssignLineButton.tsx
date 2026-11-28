import { useState } from "react";
import { ChevronDown } from "lucide-react";
import { api } from "../api";
import { openMenu, useMenuOpenOn, type MenuEntry } from "../components/menu";
import { attachInvoiceTo } from "../documents/addFlow";
import { useT } from "../i18n";
import { showError, undoToast } from "../lib/undoToast";
import { useOpenDocuments } from "../queries/documents";
import { useStore } from "../state/store";

/** What a bank line without its invoice can get: a new PDF, one of the year's open documents, or a look at the line. */
export function AssignLineButton({ year, lineId, title }: { year: number; lineId: string; title: string }) {
  const [button, setButton] = useState<HTMLButtonElement | null>(null);
  const open = useMenuOpenOn(button);
  const { data: documents = [] } = useOpenDocuments(year);
  const text = useT().pages.year;
  const showLine = (edit: boolean) =>
    api
      .lineAccount(lineId)
      .then((accountId) => useStore.getState().navigate({ page: "account", accountId, lineId, edit }))
      .catch(showError);
  const give = (documentId: string) =>
    api
      .documentEdit(documentId, { field: "link", line: lineId })
      .then((label) => label && undoToast(label))
      .catch(showError);
  const entries: MenuEntry[] = [
    { text: text.attachPdf, run: () => void attachInvoiceTo(lineId) },
    { caption: text.toOpenDocument },
    ...(documents.length > 0 ? documents.map((d) => ({ text: d.title, hint: d.detail, run: () => void give(d.id) })) : [{ text: text.noOpenDocuments, enabled: false }]),
    "separator",
    { text: text.editLine, run: () => void showLine(true) },
    { text: text.showLine, run: () => void showLine(false) },
  ];
  return (
    <button ref={setButton} type="button" className="btn btn--small" aria-haspopup="menu" aria-expanded={open} aria-label={text.assignLine(title)} onClick={(e) => openMenu(entries, e.currentTarget, text.assign)}>
      {text.assign}
      <ChevronDown size={12} />
    </button>
  );
}

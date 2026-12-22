import { useState } from "react";
import { Disclosure } from "@burrow/ui";
import { DetailLayout } from "../documents/DetailLayout";
import { DocumentForm } from "../documents/DocumentForm";
import { ExcludeSheet } from "../documents/ExcludeSheet";
import { HistoryList } from "../documents/HistoryList";
import { useDocument, useDocumentHistory } from "../queries/documents";
import { EmptyPage } from "./EmptyPage";
import { useT } from "../i18n";

/** An invoice: its PDF over most of the page, the payment-first form and its History in the sidebar. */
export function DocumentPage({ documentId }: { documentId: string }) {
  const { data: doc, isError } = useDocument(documentId);
  const { data: history = [] } = useDocumentHistory(documentId);
  const [excluding, setExcluding] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const text = useT().pages.document;
  const titles = useT().shell.titles;
  if (isError) return <EmptyPage title={text.missingTitle} text={text.missingText} />;
  return (
    <>
      <DetailLayout source={{ kind: "document", id: documentId }} version={doc?.file} label={doc?.title ?? titles.document} fileTitle={doc?.file}>
        {doc && <DocumentForm doc={doc} onExclude={() => setExcluding(true)} />}
        <div className="detail__history">
          <Disclosure title={text.history} open={historyOpen} onToggle={setHistoryOpen}>
            <HistoryList entries={history} />
            <div className="doc-history__note">{text.historyNote}</div>
          </Disclosure>
        </div>
        <p className="add-doc__hint">{text.selectHint}</p>
      </DetailLayout>
      {excluding && doc && <ExcludeSheet documentId={doc.id} title={doc.title} onClose={() => setExcluding(false)} />}
    </>
  );
}

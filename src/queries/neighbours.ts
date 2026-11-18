import { useQuery, type QueryKey } from "@tanstack/react-query";
import { api, type PdfSource, type SourceKind } from "../api";
import { DOCUMENTS_KEY } from "./documents";
import { OTHERS_KEY } from "./others";
import { PAYSLIPS_KEY } from "./payslips";
import { STATEMENTS_LIST_KEY } from "./statements";

/** Each kind's list: whatever refreshes the list refreshes the neighbours in it. */
const LIST_KEYS: Record<SourceKind, QueryKey> = { document: DOCUMENTS_KEY, statement: STATEMENTS_LIST_KEY, payslip: PAYSLIPS_KEY, other: OTHERS_KEY };

/** The PDFs before and after `source` in its tab's list; the last answer stays while the next one loads. */
export const useNeighbours = (source: PdfSource, year: number | null) =>
  useQuery({ queryKey: [...LIST_KEYS[source.kind], "neighbours", source.id, year], queryFn: () => api.pdfNeighbours(source, year), placeholderData: (previous) => previous });

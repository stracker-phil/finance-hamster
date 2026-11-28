import { useQuery, type QueryClient, type QueryKey } from "@tanstack/react-query";
import { api, type DocumentView, type OtherView, type PayslipView, type PdfSource, type SourceKind, type StatementView, type Target } from "../api";
import { DOCUMENT_KEY } from "./documents";
import { OTHER_KEY } from "./others";
import { PAYSLIP_KEY } from "./payslips";
import { STATEMENT_KEY } from "./statements";

export const SEQUENCE_KEY = ["pdf-sequence"] as const;

/** The list a document's page was opened from: the tax year (null for Dokumente), its filter and its order. */
export interface Origin {
  year: number | null;
  query: string;
  byMonth: boolean;
}

/** The PDFs of `kind` as the list showed them when the page was entered. Fetched on entering and kept while
 *  stepping: no list's key covers it, and it is dropped once the page is left. */
export const usePdfSequence = (kind: SourceKind, origin: Origin) =>
  useQuery({
    queryKey: [...SEQUENCE_KEY, kind, origin.year, origin.query, origin.byMonth],
    queryFn: () => api.pdfSequence(kind, origin.year, origin.query, origin.byMonth),
    refetchOnMount: "always",
    gcTime: 0,
  });

export function idOf(target: Target): string {
  switch (target.page) {
    case "document":
      return target.documentId;
    case "statement":
      return target.statementId;
    case "payslip":
      return target.payslipId;
    case "other":
      return target.otherId;
    default:
      return "";
  }
}

export interface Place {
  previous: Target | null;
  next: Target | null;
  /** 1-based. */
  at: number;
  total: number;
}

/** Where `id` stands in `sequence`; null when it isn't there. */
export function placeIn(sequence: Target[] | undefined, id: string): Place | null {
  const at = sequence?.findIndex((t) => idOf(t) === id) ?? -1;
  if (!sequence || at < 0) return null;
  return { previous: sequence[at - 1] ?? null, next: sequence[at + 1] ?? null, at: at + 1, total: sequence.length };
}

type Detail = DocumentView | StatementView | PayslipView | OtherView;

/** The detail query of a PDF's page, under the key its page's own hook uses. */
export function detailQuery({ kind, id }: PdfSource): { queryKey: QueryKey; queryFn: () => Promise<Detail>; meta: { quiet: true } } {
  const meta = { quiet: true } as const;
  switch (kind) {
    case "document":
      return { queryKey: [...DOCUMENT_KEY, id], queryFn: () => api.documentView(id), meta };
    case "statement":
      return { queryKey: [...STATEMENT_KEY, id], queryFn: () => api.statementView(id), meta };
    case "payslip":
      return { queryKey: [...PAYSLIP_KEY, id], queryFn: () => api.payslipView(id), meta };
    case "other":
      return { queryKey: [...OTHER_KEY, id], queryFn: () => api.otherView(id), meta };
    case "year_notes":
      // Shown inside the tax year page only, never as a page of its own.
      throw new Error("A year's notes have no detail page");
  }
}

/** Loads a neighbour's page before it is opened, so stepping shows its title and sidebar at once. */
export const prefetchDetail = (client: QueryClient, source: PdfSource) => void client.prefetchQuery(detailQuery(source));

/** The title of the PDF a page shows, for the header; undefined while loading or without a source. */
export const useDetailTitle = (source: PdfSource | null) =>
  useQuery({ ...detailQuery(source ?? { kind: "document", id: "" }), enabled: source !== null, select: (detail) => detail.title }).data;

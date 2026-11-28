import { useQuery } from "@tanstack/react-query";
import { api } from "../api";
import type { ReviewBatch } from "../state/route";
import { EMPTY_FILTER } from "../statements/filter/conditions";

export const REVIEW_KEY = ["review-queue"] as const;
export const LINE_DETAILS_KEY = ["line-details"] as const;

/** The waiting lines, of `accountId` only when given, and only those `batch` keeps. */
export const useReviewQueue = (accountId?: string, batch?: ReviewBatch) =>
  useQuery({
    queryKey: [...REVIEW_KEY, accountId ?? null, batch ?? null],
    queryFn: () => api.reviewQueue(accountId ?? null, batch?.query ?? "", batch?.lineFilter ?? EMPTY_FILTER),
  });

/** A bank line as the Review card shows it. */
export const useLineDetails = (lineId: string) => useQuery({ queryKey: [...LINE_DETAILS_KEY, lineId], queryFn: () => api.lineDetails(lineId) });

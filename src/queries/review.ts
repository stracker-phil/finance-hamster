import { useQuery } from "@tanstack/react-query";
import { api } from "../api";

export const REVIEW_KEY = ["review-queue"] as const;

/** The waiting lines, of `accountId` only when given. */
export const useReviewQueue = (accountId?: string) =>
  useQuery({ queryKey: [...REVIEW_KEY, accountId ?? null], queryFn: () => api.reviewQueue(accountId ?? null) });

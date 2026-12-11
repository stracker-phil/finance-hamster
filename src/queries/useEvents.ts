import { useEffect } from "react";
import { partialMatchKey, useQueryClient, type QueryClient, type QueryKey } from "@tanstack/react-query";
import { api, type EventName } from "../api";
import { useStore } from "../state/store";
import { ACCOUNTS_KEY } from "./accounts";
import { BACKUP_INCLUDED_KEY } from "./app";
import { COMMANDS_KEY } from "./commands";
import { ARCHIVE_KEY, DELETIONS_KEY, DOCUMENT_KEY, DOCUMENT_LINES_KEY, DOCUMENTS_KEY, ESTIMATE_KEY, HISTORY_KEY, LOG_KEY, OPEN_DOCUMENTS_KEY, VENDORS_KEY } from "./documents";
import { FILE_CHECK_KEY, STATUS_KEY } from "./integrity";
import { LINE_RULES_KEY } from "./lineRules";
import { LINE_DETAILS_KEY, REVIEW_KEY } from "./review";
import { TODAY_KEY } from "./today";
import { ELSEWHERE_KEY, YEAR_CATEGORIES_KEY, YEAR_KEY, YEAR_NOTES_KEY } from "./year";
import { MATCH_COUNT_KEY, SUBSCRIPTION_KEY, SUBSCRIPTIONS_KEY } from "./subscriptions";
import { ACCOUNT_LINES_KEY, COVERAGE_KEY, STATEMENT_KEY, STATEMENTS_LIST_KEY } from "./statements";
import { OTHER_KEY, OTHERS_KEY } from "./others";
import { RULES_KEY, TAX_YEARS_KEY } from "./taxYears";
import { PAYSLIP_KEY, PAYSLIPS_KEY } from "./payslips";
import { PROFILES_KEY } from "./profiles";
import { NOTIFICATIONS_KEY } from "./notifications";

/** The views that depend on today's date. */
const DATE_KEYS: QueryKey[] = [TODAY_KEY, COVERAGE_KEY, SUBSCRIPTIONS_KEY, SUBSCRIPTION_KEY, ARCHIVE_KEY, YEAR_KEY, TAX_YEARS_KEY, STATUS_KEY];

/** The query keys each Rust event makes stale; a feature adds its event here, or its table to `TABLE_KEYS`. */
export const INVALIDATIONS: Partial<Record<EventName, QueryKey[]>> = {
  // Every view Rust formats follows the language, its number format included.
  settings_changed: [[]],
  files_checked: [FILE_CHECK_KEY, STATUS_KEY],
  rates_changed: [DOCUMENT_KEY],
  commands_changed: [COMMANDS_KEY],
  profiles_changed: [PROFILES_KEY],
  notifications_changed: [NOTIFICATIONS_KEY, TODAY_KEY],
  // The views that count days or follow the calendar; the window may have slept through midnight.
  day_changed: DATE_KEYS,
  // Time Machine's exclusions also change outside the app.
  window_opened: [...DATE_KEYS, BACKUP_INCLUDED_KEY],
};

/** The query keys a `data_changed` for each table makes stale; `STATUS_KEY` (the journal count) always is. */
export const TABLE_KEYS: Record<string, QueryKey[]> = {
  accounts: [LINE_DETAILS_KEY, PAYSLIPS_KEY, PAYSLIP_KEY, ACCOUNTS_KEY, COVERAGE_KEY, ACCOUNT_LINES_KEY, STATEMENTS_LIST_KEY, STATEMENT_KEY, LINE_RULES_KEY, REVIEW_KEY, SUBSCRIPTION_KEY, DOCUMENT_KEY, DOCUMENT_LINES_KEY, ELSEWHERE_KEY, TODAY_KEY],
  statements: [PAYSLIPS_KEY, PAYSLIP_KEY, COVERAGE_KEY, ACCOUNT_LINES_KEY, STATEMENTS_LIST_KEY, STATEMENT_KEY, ELSEWHERE_KEY, TODAY_KEY],
  others: [OTHERS_KEY, OTHER_KEY, COVERAGE_KEY, ELSEWHERE_KEY],
  transactions: [LINE_DETAILS_KEY, PAYSLIPS_KEY, PAYSLIP_KEY, STATEMENTS_LIST_KEY, STATEMENT_KEY, MATCH_COUNT_KEY, SUBSCRIPTIONS_KEY, SUBSCRIPTION_KEY, ACCOUNT_LINES_KEY, LINE_RULES_KEY, COVERAGE_KEY, REVIEW_KEY, DOCUMENT_LINES_KEY, YEAR_KEY, ELSEWHERE_KEY, TODAY_KEY],
  rules: [LINE_RULES_KEY, TODAY_KEY],
  decisions: [LINE_RULES_KEY, COVERAGE_KEY, ACCOUNT_LINES_KEY, REVIEW_KEY, YEAR_KEY, ELSEWHERE_KEY, SUBSCRIPTIONS_KEY, SUBSCRIPTION_KEY, MATCH_COUNT_KEY, TODAY_KEY],
  documents: [OPEN_DOCUMENTS_KEY, DOCUMENT_KEY, DOCUMENT_LINES_KEY, DOCUMENTS_KEY, ACCOUNT_LINES_KEY, VENDORS_KEY, HISTORY_KEY, LOG_KEY, ARCHIVE_KEY, COVERAGE_KEY, YEAR_KEY, ELSEWHERE_KEY, TODAY_KEY],
  vendors: [OPEN_DOCUMENTS_KEY, DOCUMENT_KEY, DOCUMENTS_KEY, ACCOUNT_LINES_KEY, VENDORS_KEY, HISTORY_KEY, LOG_KEY, YEAR_KEY, ELSEWHERE_KEY, TODAY_KEY],
  document_links: [OPEN_DOCUMENTS_KEY, DOCUMENT_KEY, DOCUMENT_LINES_KEY, DOCUMENTS_KEY, ACCOUNT_LINES_KEY, HISTORY_KEY, LOG_KEY, YEAR_KEY, ELSEWHERE_KEY, TODAY_KEY],
  deletions: [OPEN_DOCUMENTS_KEY, DELETIONS_KEY, LOG_KEY, ARCHIVE_KEY, YEAR_KEY, ELSEWHERE_KEY, TODAY_KEY],
  answers: [YEAR_KEY, TODAY_KEY],
  year_notes: [YEAR_NOTES_KEY],
  snapshots: [YEAR_NOTES_KEY],
  hidden_items: [YEAR_KEY, YEAR_CATEGORIES_KEY, TODAY_KEY],
  entries: [YEAR_KEY, COVERAGE_KEY, TODAY_KEY],
  payslips: [PAYSLIPS_KEY, PAYSLIP_KEY, COVERAGE_KEY, YEAR_KEY, ELSEWHERE_KEY, TODAY_KEY],
  subscriptions: [SUBSCRIPTIONS_KEY, SUBSCRIPTION_KEY, MATCH_COUNT_KEY, REVIEW_KEY, ACCOUNT_LINES_KEY, YEAR_KEY, TODAY_KEY],
  plans: [SUBSCRIPTIONS_KEY, SUBSCRIPTION_KEY, MATCH_COUNT_KEY, REVIEW_KEY, ACCOUNT_LINES_KEY, TODAY_KEY],
  tax_years: [ESTIMATE_KEY, YEAR_CATEGORIES_KEY, TAX_YEARS_KEY, RULES_KEY, LINE_RULES_KEY, REVIEW_KEY, ACCOUNT_LINES_KEY, COVERAGE_KEY, DOCUMENT_KEY, DOCUMENTS_KEY, VENDORS_KEY, HISTORY_KEY, LOG_KEY, PAYSLIPS_KEY, PAYSLIP_KEY, SUBSCRIPTIONS_KEY, SUBSCRIPTION_KEY, YEAR_KEY, YEAR_NOTES_KEY, ELSEWHERE_KEY, TODAY_KEY],
};

/** Marks every query under one of `keys` stale once and refetches the shown ones. A refetch already running
 *  restarts, as it may have read the data before this change. */
function invalidate(client: QueryClient, keys: QueryKey[]) {
  void client.invalidateQueries({ predicate: (query) => keys.some((key) => partialMatchKey(query.queryKey, key)) }, { cancelRefetch: true });
}

/** Subscribes to the invalidation events and `data_changed` while mounted; refetches the queries they name.
 *  A profile switch drops every query and resets the window's state. */
export function useEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const unlisten = [
      ...Object.entries(INVALIDATIONS).map(([event, keys]) => api.listen(event as EventName, () => invalidate(client, keys))),
      api.listen("data_changed", ({ tables }) => invalidate(client, [STATUS_KEY, ...tables.flatMap((t) => TABLE_KEYS[t] ?? [])])),
      api.listen("profile_switched", () => {
        useStore.getState().leaveProfile();
        void client.resetQueries();
      }),
    ];
    return () => unlisten.forEach((p) => void p.then((fn) => fn()).catch(() => {}));
  }, [client]);
}

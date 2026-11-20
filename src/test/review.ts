import type { ActionOption, ItemOption, ReviewLine, ReviewQueue } from "../api";

/** A demo line waiting for a decision, with `patch` applied. */
export function reviewLine(patch: Partial<ReviewLine> = {}): ReviewLine {
  return {
    id: "line-1",
    accountName: "Private",
    accountLetter: "P",
    accountTone: 0,
    date: "Tue, 10 Nov",
    title: "Example Bookshop",
    amount: "−€34.90",
    raw: "Example Bookshop Vienna\nBooking text 4711",
    key: "EXAMPLEBOOKS",
    suggestion: null,
    itemKey: null,
    itemWhy: null,
    planChanged: null,
    ...patch,
  };
}

/** The items the ANV action can assign. */
export const ITEMS: ItemOption[] = [
  { key: "kz-169", label: "KZ 169 · Digital work equipment", kz: "169" },
  { key: "kz-720", label: "KZ 720 · Professional literature", kz: "720" },
];

/** The answers to "What is this line?" as Rust sends them, in English. */
export const ACTIONS: ActionOption[] = [
  { action: "anv", label: "ANV", hint: "Counts for the tax year", makesRule: true, missing: "Choose the item it counts as" },
  { action: "subscription", label: "Subscription", hint: "Recurring payment", makesRule: false, missing: "Choose the subscription it belongs to" },
  { action: "ignore", label: "Ignore", hint: "Not relevant", makesRule: true, missing: null },
];

/** A demo review queue, with `patch` applied. */
export function reviewQueue(patch: Partial<ReviewQueue> = {}): ReviewQueue {
  return { lines: [reviewLine()], items: ITEMS, subscriptions: [], actions: ACTIONS, accounts: [], elsewhere: 0, ...patch };
}

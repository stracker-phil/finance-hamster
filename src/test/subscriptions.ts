import type { EndedRowView, MatchCount, PlanChanged, PlanForm, SubscriptionDetail, SubscriptionForm, SubscriptionGroup, SubscriptionRowView, SubscriptionsOverview, SubscriptionsView } from "../api";
import { ITEMS } from "./review";

/** The interval choices as Rust sends them, in English. */
export const INTERVALS: SubscriptionsView["intervals"] = [
  { value: "monthly", label: "Monthly" },
  { value: "every_two_months", label: "Every 2 Months" },
  { value: "quarterly", label: "Quarterly" },
  { value: "yearly", label: "Yearly" },
];

/** The reminder choices as Rust sends them, in English. */
export const REMINDERS: SubscriptionsView["reminders"] = [
  { value: "off", label: "Off" },
  { value: "one_day", label: "1 day before" },
  { value: "three_days", label: "3 days before" },
  { value: "one_week", label: "1 week before" },
];

/** A demo subscription form, with `patch` applied. */
export function subscriptionForm(patch: Partial<SubscriptionForm> = {}): SubscriptionForm {
  return {
    name: "Lumen AI",
    tone: 1,
    category: "AI & Software",
    active: true,
    endedOn: null,
    amount: "20.00",
    currency: "EUR",
    interval: "monthly",
    start: "2026-01-15",
    reminder: "off",
    itemKey: null,
    matchText: "LUMEN AI",
    exactOnly: false,
    notes: "",
    ...patch,
  };
}

/** A demo Change Plan form, with `patch` applied. */
export function planForm(patch: Partial<PlanForm> = {}): PlanForm {
  return { name: "", amount: "25.00", currency: "EUR", interval: "monthly", start: "2026-11-10", ...patch };
}

/** A demo list row, with `patch` applied. */
export function subscriptionRow(patch: Partial<SubscriptionRowView> = {}): SubscriptionRowView {
  return { id: "sub-1", name: "Lumen AI", letter: "L", tone: 1, anv: false, interval: "Monthly", change: null, next: "15 Dec", amount: "€20.00", ...patch };
}

/** A demo group of rows, with `patch` applied. */
export function subscriptionGroup(patch: Partial<SubscriptionGroup> = {}): SubscriptionGroup {
  return { label: "Next 30 days", total: "€20.00", rows: [subscriptionRow()], ...patch };
}

/** A demo ended row, with `patch` applied. */
export function endedRow(patch: Partial<EndedRowView> = {}): EndedRowView {
  return { id: "sub-9", name: "Old Streaming", letter: "O", tone: 2, interval: "Monthly", ended: "Ended 31 Mar", ...patch };
}

const MONTH_LABELS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** A demo overview: twelve months charging €20.00 each, the last one still running; `patch` applied. */
export function subscriptionsOverview(patch: Partial<SubscriptionsOverview> = {}): SubscriptionsOverview {
  return {
    active: 1,
    monthly: "€20.00",
    yearly: "€240.00",
    charged: "€240.00",
    months: MONTH_LABELS.map((label, i) => ({ label, cents: 2000, amount: "€20.00", current: i === 11 })),
    categories: [
      { key: "AI & Software", label: "AI & Software", monthly: "€20.00" },
      { key: "Media", label: "Media", monthly: "€9.00" },
    ],
    ...patch,
  };
}

/** A demo subscriptions view, with `patch` applied. */
export function subscriptionsView(patch: Partial<SubscriptionsView> = {}): SubscriptionsView {
  return { groups: [subscriptionGroup()], ended: [], empty: false, overview: subscriptionsOverview(), categories: ["AI & Software", "Media"], items: ITEMS, intervals: INTERVALS, reminders: REMINDERS, tones: 6, ...patch };
}

/** A demo live count of a form, with `patch` applied. */
export function matchCount(patch: Partial<MatchCount> = {}): MatchCount {
  return { text: "", count: 0, letter: "L", startLabel: "First charge", ...patch };
}

/** A demo detail, with `patch` applied. */
export function subscriptionDetail(patch: Partial<SubscriptionDetail> = {}): SubscriptionDetail {
  return {
    id: "sub-1",
    name: "Lumen AI",
    letter: "L",
    tone: 1,
    interval: "Monthly",
    amount: "€20.00",
    next: "15 Dec",
    ended: null,
    year: 2026,
    timeline: [
      { label: "J", plan: 0, tip: "Jan · Plus" },
      { label: "F", plan: null, tip: "Feb" },
    ],
    plans: [{ name: "Plus", price: "€20.00 monthly", when: "since 15 Jan" }],
    anv: "Not for ANV",
    reminder: "Off",
    rule: "LUMEN AI",
    notes: [],
    charges: [{ id: "tx-1", date: "15 Nov", account: "Private", amount: "−€20.00" }],
    form: subscriptionForm(),
    currentPlan: "Plus · €20.00 monthly",
    ...patch,
  };
}

/** A demo "plan changed?" hint on a review line, with `patch` applied. */
export function planChanged(patch: Partial<PlanChanged> = {}): PlanChanged {
  return { subscriptionId: "sub-1", name: "Lumen AI", text: "Lumen AI charged €25.00 instead of €20.00.", amount: "25.00", currency: "EUR", date: "2026-11-10", ...patch };
}

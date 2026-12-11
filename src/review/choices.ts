import type { Action, ActionOption, PlanChanged, ReviewLine, SubscriptionOption } from "../api";
import { t } from "../i18n";
import { missingFor } from "./decide";

/** One answer to "What is this line?": its key picks it, the confirm button runs it. */
export interface Choice {
  key: string;
  label: string;
  hint: string;
  /** Absent for a "Plan changed?" line's choices. */
  action?: Action;
  suggested?: boolean;
  /** "Always" can add a rule with it. */
  makesRule?: boolean;
  confirm: string;
  /** What confirming does, in one sentence. */
  outcome: string;
  /** Why confirming isn't possible yet. */
  blocked?: string;
  run: () => void;
}

/** The keys that pick a line's choices, a "Plan changed?" card's choices, confirm the choice and skip a line. */
export const KEYS: Record<Action, string> = { anv: "A", subscription: "S", ignore: "I" };
export const PLAN_KEYS = { updatePlan: "U", once: "O", no: "N" } as const;
export const CONFIRM_KEY = "Enter";
export const SKIP_KEY = "J";

/** What confirming runs; the page owns the writes. */
export interface Runs {
  decide: (action: Action, subscriptionId: string | null) => void;
  setUp: () => void;
  updatePlan: () => void;
  /** "No, not this subscription": the line is asked like any other. */
  notThis: () => void;
}

/** "Is this <subscription>?" for a charge at another amount than its plan. */
export function planChoices(plan: PlanChanged, runs: Runs): Choice[] {
  const text = t().review.choices;
  return [
    {
      key: PLAN_KEYS.updatePlan,
      label: text.newPrice,
      hint: text.newPriceHint,
      confirm: text.updatePlan,
      outcome: text.updatePlanOutcome(plan.name, plan.amount, plan.currency),
      run: runs.updatePlan,
    },
    {
      key: PLAN_KEYS.once,
      label: text.once,
      hint: text.onceHint,
      confirm: text.oneOff,
      outcome: text.oneOffOutcome(plan.name),
      run: () => runs.decide("subscription", plan.subscriptionId),
    },
    {
      key: PLAN_KEYS.no,
      label: text.no,
      hint: text.notName(plan.name),
      confirm: text.notThis,
      outcome: text.notThisOutcome,
      run: runs.notThis,
    },
  ];
}

interface Picks {
  /** The item an ANV decision counts for, and its label; null until one is chosen. */
  itemKey: string | null;
  itemLabel: string | undefined;
  /** The existing subscription picked for a Subscription decision; absent for a new one. */
  linked: SubscriptionOption | undefined;
  /** The Always rule's term while it is on. */
  ruleTerm: string | null;
}

/** A line's three choices, named and checked as Rust's `actions` say. */
export function lineChoices(line: ReviewLine, actions: ActionOption[], { itemKey, itemLabel, linked, ruleTerm }: Picks, runs: Runs): Choice[] {
  const text = t().review.choices;
  const also = ruleTerm ? text.also(ruleTerm) : "";
  const option = (action: Action) => actions.find((a) => a.action === action);
  const base = (action: Action) => ({
    key: KEYS[action],
    label: option(action)?.label ?? "",
    hint: option(action)?.hint ?? "",
    action,
    makesRule: option(action)?.makesRule ?? false,
    suggested: action === line.suggestion,
  });
  const missingItem = missingFor(option("anv"), { itemKey, subscriptionId: null });
  return [
    {
      ...base("anv"),
      confirm: text.countAsAnv,
      ...(missingItem ? { outcome: "", blocked: missingItem } : { outcome: text.anvOutcome(itemLabel ?? "", also) }),
      run: () => runs.decide("anv", null),
    },
    linked
      ? { ...base("subscription"), confirm: text.linkTo(linked.name), outcome: text.becomesCharge(linked.name), run: () => runs.decide("subscription", linked.id) }
      : { ...base("subscription"), confirm: text.setUp, outcome: text.setUpOutcome, run: runs.setUp },
    {
      ...base("ignore"),
      confirm: text.ignoreLine,
      outcome: text.ignoreOutcome(also),
      run: () => runs.decide("ignore", null),
    },
  ];
}

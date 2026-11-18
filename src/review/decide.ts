import { api, toAppError, type Action, type ActionOption } from "../api";

/** What a hand decision sends; Rust checks it and makes no rule where the action makes none. */
export interface Decision {
  lineId: string;
  action: Action;
  itemKey: string | null;
  subscriptionId: string | null;
  always: boolean;
  /** The text an Always rule matches; null for the line's key. */
  term: string | null;
}

/** Rust's message for a choice whose pick is missing (the item of ANV, the subscription of a charge); none once
 *  picked. */
export function missingFor(option: ActionOption | undefined, picks: { itemKey: string | null; subscriptionId: string | null }): string | undefined {
  if (!option?.missing) return undefined;
  const picked = option.action === "anv" ? picks.itemKey : picks.subscriptionId;
  return picked ? undefined : option.missing;
}

/** Decides a line by hand, the one way Review and the Change sheet do; resolves to the label of the change. */
export const decideLine = (d: Decision) => api.reviewDecide(d.lineId, d.action, d.itemKey, d.subscriptionId, d.always, d.term);

/** A refused decision as both show it under the choice: the message, and the field it is about. */
export function decideError(e: unknown): { message: string; field: string | null } {
  const failure = toAppError(e);
  return { message: failure.field?.message ?? failure.message, field: failure.field?.path ?? null };
}

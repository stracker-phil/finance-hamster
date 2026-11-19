import type { AmountOp, DateOp, Direction, LineCondition, LineFilter } from "../../api";

export type ConditionField = LineCondition["field"];

export const EMPTY_FILTER: LineFilter = { open: false, conditions: [] };

export const AMOUNT_OPS: AmountOp[] = ["equals", "above", "below"];
export const DATE_OPS: DateOp[] = ["on", "before", "after", "lastDays", "inMonth"];
export const DIRECTIONS: Direction[] = ["incoming", "outgoing"];

const FIELDS: ConditionField[] = ["amount", "date", "direction", "anvItem", "subscription", "noReceipt", "notIgnored"];

/** The fields a list offers: the account only where several accounts are listed; the header's filter field searches
 *  the descriptions (ADR 0071). */
export const fieldsFor = (allAccounts: boolean): ConditionField[] => (allAccounts ? ["account", ...FIELDS] : FIELDS);

/** A fresh condition on `field`, empty until its value is typed. */
export function newCondition(field: ConditionField): LineCondition {
  switch (field) {
    case "account":
      return { field, ids: [] };
    case "amount":
      return { field, op: "above", value: "" };
    case "date":
      return { field, op: "after", value: "" };
    case "direction":
      return { field, value: "incoming" };
    case "anvItem":
    case "subscription":
      return { field, value: "" };
    case "noReceipt":
    case "notIgnored":
      return { field };
  }
}

/** The value a date operator starts with when picked; a day value carries over between on, before and after. */
export function withDateOp(condition: Extract<LineCondition, { field: "date" }>, op: DateOp): LineCondition {
  const kind = (o: DateOp) => (o === "lastDays" ? "days" : o === "inMonth" ? "month" : "day");
  return { ...condition, op, value: kind(op) === kind(condition.op) ? condition.value : op === "lastDays" ? "30" : "" };
}

import type { AmountOp, DateOp, LineCondition, LineFilter } from "../../api";

export type ConditionField = LineCondition["field"];

export const EMPTY_FILTER: LineFilter = { show: "all", conditions: [] };

export const AMOUNT_OPS: AmountOp[] = ["equals", "above", "below"];
export const DATE_OPS: DateOp[] = ["on", "before", "after", "lastDays", "inMonth"];

/** The fields a list offers: the account only where several accounts are listed. */
export const fieldsFor = (allAccounts: boolean): ConditionField[] => (allAccounts ? ["account", "description", "amount", "date"] : ["description", "amount", "date"]);

/** A fresh condition on `field`, empty until its value is typed. */
export function newCondition(field: ConditionField): LineCondition {
  switch (field) {
    case "account":
      return { field, ids: [] };
    case "description":
      return { field, text: "" };
    case "amount":
      return { field, op: "above", value: "" };
    case "date":
      return { field, op: "after", value: "" };
  }
}

/** The value a date operator starts with when picked; a day value carries over between on, before and after. */
export function withDateOp(condition: Extract<LineCondition, { field: "date" }>, op: DateOp): LineCondition {
  const kind = (o: DateOp) => (o === "lastDays" ? "days" : o === "inMonth" ? "month" : "day");
  return { ...condition, op, value: kind(op) === kind(condition.op) ? condition.value : op === "lastDays" ? "30" : "" };
}

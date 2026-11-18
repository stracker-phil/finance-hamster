import type { EndedRowView, SubscriptionRowView, SubscriptionsView } from "../api";

/** Where each row stood when the page opened, and how it looked last: the list keeps this order while the page
 *  is open, so a click never moves another row under the cursor (docs/ux.md → Stable controls). */
export interface Placement {
  groups: { label: string; total: string; ids: string[] }[];
  ended: string[];
  active: Map<string, SubscriptionRowView>;
  endedRows: Map<string, EndedRowView>;
}

/** What happened to a row during this visit, if anything. */
export type RowChange = "ended" | "resumed" | "deleted" | null;

export interface ShownActive {
  row: SubscriptionRowView;
  change: Exclude<RowChange, "resumed">;
}

export interface ShownEnded {
  row: EndedRowView;
  change: Exclude<RowChange, "ended">;
}

export interface ShownView {
  groups: { label: string; total: string; rows: ShownActive[] }[];
  ended: ShownEnded[];
}

const rowsById = <T extends { id: string }>(rows: T[]) => new Map(rows.map((row) => [row.id, row]));

/** The order as `view` has it. */
export function place(view: SubscriptionsView): Placement {
  return {
    groups: view.groups.map((group) => ({ label: group.label, total: group.total, ids: group.rows.map((row) => row.id) })),
    ended: view.ended.map((row) => row.id),
    active: rowsById(view.groups.flatMap((group) => group.rows)),
    endedRows: rowsById(view.ended),
  };
}

/** `placement` with the rows' latest look; a row it has never seen joins its group (or Ended) at the end. */
export function merge(placement: Placement, view: SubscriptionsView): Placement {
  const placed = new Set([...placement.groups.flatMap((group) => group.ids), ...placement.ended]);
  const groups = placement.groups.map((group) => ({ ...group, ids: [...group.ids] }));
  let after = -1;
  for (const group of view.groups) {
    let at = groups.findIndex((g) => g.label === group.label);
    if (at === -1) {
      at = after + 1;
      groups.splice(at, 0, { label: group.label, total: group.total, ids: [] });
    }
    groups[at].total = group.total;
    groups[at].ids.push(...group.rows.map((row) => row.id).filter((id) => !placed.has(id)));
    after = at;
  }
  return {
    groups,
    ended: [...placement.ended, ...view.ended.map((row) => row.id).filter((id) => !placed.has(id))],
    active: new Map([...placement.active, ...rowsById(view.groups.flatMap((group) => group.rows))]),
    endedRows: new Map([...placement.endedRows, ...rowsById(view.ended)]),
  };
}

/** The rows in their kept places, each as it looks now; one that ended, resumed or was deleted meanwhile stays
 *  where it was, as it looked last, marked. */
export function shown(placement: Placement, view: SubscriptionsView): ShownView {
  const activeNow = rowsById(view.groups.flatMap((group) => group.rows));
  const endedNow = rowsById(view.ended);
  const groups = placement.groups
    .map((group) => ({
      label: group.label,
      total: group.total,
      rows: group.ids.map((id): ShownActive => {
        const row = activeNow.get(id);
        if (row) return { row, change: null };
        return { row: placement.active.get(id) as SubscriptionRowView, change: endedNow.has(id) ? "ended" : "deleted" };
      }),
    }));
  const ended = placement.ended.map((id): ShownEnded => {
    const row = endedNow.get(id);
    if (row) return { row, change: null };
    return { row: placement.endedRows.get(id) as EndedRowView, change: activeNow.has(id) ? "resumed" : "deleted" };
  });
  return { groups, ended };
}

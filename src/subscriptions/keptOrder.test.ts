import { describe, expect, it } from "vitest";
import { endedRow, subscriptionGroup, subscriptionRow, subscriptionsView } from "../test/subscriptions";
import { merge, place, shown } from "./keptOrder";

const lumen = () => subscriptionRow({ id: "a", name: "Lumen AI" });
const pixel = () => subscriptionRow({ id: "b", name: "Pixel Cloud" });
const reader = () => subscriptionRow({ id: "c", name: "Daily Reader" });
const oldStreaming = () => endedRow({ id: "e1", name: "Old Streaming" });
const retiredRadio = () => endedRow({ id: "e2", name: "Retired Radio" });

const view = (groups: [string, ReturnType<typeof lumen>[]][], ended: ReturnType<typeof oldStreaming>[] = []) =>
  subscriptionsView({ groups: groups.map(([label, rows]) => subscriptionGroup({ label, total: `${label} total`, rows })), ended });

const idsOf = (placement: ReturnType<typeof place>) => ({ groups: placement.groups.map((g) => [g.label, g.ids]), ended: placement.ended });

describe("keptOrder", () => {
  describe("place", () => {
    it("takes the order of the view, group by group, with the ended rows after", () => {
      const placement = place(view([["Next 30 days", [lumen(), pixel()]], ["Later", [reader()]]], [oldStreaming()]));

      expect(idsOf(placement)).toEqual({ groups: [["Next 30 days", ["a", "b"]], ["Later", ["c"]]], ended: ["e1"] });
      expect(placement.groups[1].total).toBe("Later total");
    });

    it("remembers how each row looks", () => {
      const placement = place(view([["Next 30 days", [lumen()]]], [oldStreaming()]));

      expect(placement.active.get("a")?.name).toBe("Lumen AI");
      expect(placement.endedRows.get("e1")?.name).toBe("Old Streaming");
    });
  });

  describe("merge", () => {
    const start = () => place(view([["Next 30 days", [lumen(), pixel()]]], [oldStreaming()]));

    it("keeps the placed order when the view orders the rows differently", () => {
      const merged = merge(start(), view([["Next 30 days", [pixel(), lumen()]]], [oldStreaming()]));

      expect(idsOf(merged)).toEqual({ groups: [["Next 30 days", ["a", "b"]]], ended: ["e1"] });
    });

    it("puts a row it has never seen at the end of its group", () => {
      const merged = merge(start(), view([["Next 30 days", [reader(), lumen(), pixel()]]], [oldStreaming()]));

      expect(idsOf(merged).groups).toEqual([["Next 30 days", ["a", "b", "c"]]]);
    });

    it("puts a newly ended row it has never seen at the end of Ended", () => {
      const merged = merge(start(), view([["Next 30 days", [lumen(), pixel()]]], [retiredRadio(), oldStreaming()]));

      expect(merged.ended).toEqual(["e1", "e2"]);
    });

    it("keeps a row that moved to another group in the group it was placed in", () => {
      const merged = merge(start(), view([["Next 30 days", [pixel()]], ["Later", [lumen()]]], [oldStreaming()]));

      expect(idsOf(merged).groups).toEqual([["Next 30 days", ["a", "b"]], ["Later", []]]);
    });

    it("keeps a row that ended in its group instead of adding it to Ended", () => {
      const ended = endedRow({ id: "a", name: "Lumen AI" });
      const merged = merge(start(), view([["Next 30 days", [pixel()]]], [oldStreaming(), ended]));

      expect(idsOf(merged)).toEqual({ groups: [["Next 30 days", ["a", "b"]]], ended: ["e1"] });
    });

    it("inserts a new group after the group before it in the view", () => {
      const placed = place(view([["Next 30 days", [lumen()]], ["Later", [reader()]]]));

      const merged = merge(placed, view([["Next 30 days", [lumen()]], ["This year", [pixel()]], ["Later", [reader()]]]));

      expect(idsOf(merged).groups).toEqual([["Next 30 days", ["a"]], ["This year", ["b"]], ["Later", ["c"]]]);
    });

    it("inserts a new first group before the placed ones", () => {
      const placed = place(view([["Later", [reader()]]]));

      const merged = merge(placed, view([["Next 30 days", [lumen()]], ["Later", [reader()]]]));

      expect(idsOf(merged).groups).toEqual([["Next 30 days", ["a"]], ["Later", ["c"]]]);
    });

    it("takes the latest group total and the latest look of a row", () => {
      const merged = merge(start(), view([["Next 30 days", [subscriptionRow({ id: "a", name: "Lumen AI", next: "16 Dec" }), pixel()]]], [oldStreaming()]));

      expect(merged.groups[0].total).toBe("Next 30 days total");
      expect(merged.active.get("a")?.next).toBe("16 Dec");
    });

    it("keeps the look of a row the view no longer lists", () => {
      const merged = merge(start(), view([["Next 30 days", [pixel()]]]));

      expect(merged.active.get("a")?.name).toBe("Lumen AI");
      expect(merged.endedRows.get("e1")?.name).toBe("Old Streaming");
    });
  });

  describe("shown", () => {
    const placed = () => place(view([["Next 30 days", [lumen(), pixel()]]], [oldStreaming(), retiredRadio()]));

    it("shows every row unmarked when the view still has them where they were", () => {
      const current = view([["Next 30 days", [lumen(), pixel()]]], [oldStreaming(), retiredRadio()]);

      const result = shown(placed(), current);

      expect(result.groups[0].rows.map((r) => [r.row.id, r.change])).toEqual([["a", null], ["b", null]]);
      expect(result.ended.map((r) => [r.row.id, r.change])).toEqual([["e1", null], ["e2", null]]);
    });

    it("shows a row as it looks now", () => {
      const current = view([["Next 30 days", [subscriptionRow({ id: "a", name: "Lumen AI", next: "16 Dec" }), pixel()]]], [oldStreaming(), retiredRadio()]);

      expect(shown(placed(), current).groups[0].rows[0].row.next).toBe("16 Dec");
    });

    it("keeps a row that ended in its place, marked ended, as it looked last", () => {
      const current = view([["Next 30 days", [pixel()]]], [oldStreaming(), retiredRadio(), endedRow({ id: "a", name: "Lumen AI" })]);

      const row = shown(placed(), current).groups[0].rows[0];

      expect(row).toEqual({ row: lumen(), change: "ended" });
    });

    it("keeps a row that was resumed in its place in Ended, marked resumed, as it looked last", () => {
      const current = view([["Next 30 days", [lumen(), pixel(), subscriptionRow({ id: "e1", name: "Old Streaming" })]]], [retiredRadio()]);

      const result = shown(placed(), current);

      expect(result.ended.map((r) => [r.row.id, r.change])).toEqual([["e1", "resumed"], ["e2", null]]);
      expect(result.ended[0].row).toEqual(oldStreaming());
    });

    it("keeps a deleted active row marked deleted", () => {
      const current = view([["Next 30 days", [pixel()]]], [oldStreaming(), retiredRadio()]);

      expect(shown(placed(), current).groups[0].rows.map((r) => [r.row.id, r.change])).toEqual([["a", "deleted"], ["b", null]]);
    });

    it("keeps a deleted ended row marked deleted", () => {
      const current = view([["Next 30 days", [lumen(), pixel()]]], [retiredRadio()]);

      expect(shown(placed(), current).ended.map((r) => [r.row.id, r.change])).toEqual([["e1", "deleted"], ["e2", null]]);
    });

    it("keeps a group whose rows all left, with its marked rows", () => {
      const current = view([], [oldStreaming(), retiredRadio()]);

      const result = shown(placed(), current);

      expect(result.groups).toHaveLength(1);
      expect(result.groups[0].rows.every((r) => r.change === "deleted")).toBe(true);
    });
  });
});

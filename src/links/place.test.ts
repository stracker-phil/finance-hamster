import { beforeEach, describe, expect, it } from "vitest";
import type { LineFilter, Place } from "../api";
import type { Route } from "../state/route";
import { useStore } from "../state/store";
import { openPlace, placeOf, routeOf } from "./place";

const NONE: LineFilter = { open: false, conditions: [] };
const OPEN: LineFilter = { open: true, conditions: [] };
const NARROWED: LineFilter = { open: false, conditions: [{ field: "noReceipt" }] };

beforeEach(() => {
  useStore.setState({ route: { page: "today" }, back: [], forward: [], filter: "", lineFilter: NONE });
});

describe("placeOf and routeOf", () => {
  it.each<Route>([
    { page: "today" },
    { page: "subscriptions" },
    { page: "subscriptions", subscriptionId: "sub-1" },
    { page: "statements" },
    { page: "statements", year: 2025 },
    { page: "documents" },
    { page: "documents", tab: "payslips" },
    { page: "statement", statementId: "st-1" },
    { page: "other", otherId: "ot-1" },
    { page: "review" },
    { page: "review", lineId: "ln-1", accountId: "acc-1" },
    { page: "account", accountId: null },
    { page: "account", accountId: "acc-1", statementId: "st-1" },
    { page: "year", year: 2026 },
    { page: "year", year: 2026, attention: "draft", view: "months" },
    { page: "document", documentId: "doc-1", year: 2026 },
    { page: "document", documentId: "doc-1", year: null },
    { page: "payslip", payslipId: "ps-1" },
    { page: "log", year: 2026 },
    { page: "archive", year: 2025 },
  ])("brings %j back unchanged through a place", (route) => {
    expect(routeOf(placeOf(route, NONE))).toEqual(route);
  });

  it("names absent optionals as nulls", () => {
    expect(placeOf({ page: "year", year: 2026 }, NONE)).toEqual({ page: "year", year: 2026, attention: null, view: null });
  });

  it("turns null optionals of a place back into absent ones", () => {
    const place: Place = { page: "review", lineId: null, accountId: null };

    expect(routeOf(place)).toEqual({ page: "review", lineId: undefined, accountId: undefined });
  });

  describe("the Account page's line filter", () => {
    it.each([
      ["only the open lines", OPEN],
      ["conditions", NARROWED],
    ])("is carried when it narrows by %s", (_, filter) => {
      expect(placeOf({ page: "account", accountId: "acc-1" }, filter)).toMatchObject({ lineFilter: filter });
    });

    it("is left out when it does not narrow", () => {
      expect(placeOf({ page: "account", accountId: "acc-1" }, NONE)).toMatchObject({ lineFilter: null });
    });

    it("is not part of other pages", () => {
      expect(placeOf({ page: "review" }, OPEN)).not.toHaveProperty("lineFilter");
    });
  });
});

describe("openPlace", () => {
  it("shows the page and the header filter", () => {
    openPlace({ page: "year", year: 2026, attention: null, view: "months" }, "cloud");

    const state = useStore.getState();
    expect(state.route).toMatchObject({ page: "year", year: 2026, view: "months" });
    expect(state.filter).toBe("cloud");
  });

  it("sets the line filter an account place carries", () => {
    openPlace({ page: "account", accountId: "acc-1", statementId: null, lineFilter: NARROWED }, "");

    const state = useStore.getState();
    expect(state.route).toMatchObject({ page: "account", accountId: "acc-1" });
    expect(state.lineFilter).toEqual(NARROWED);
  });

  it("clears the line filter when an account place carries none", () => {
    useStore.setState({ lineFilter: OPEN });

    openPlace({ page: "account", accountId: "acc-1", statementId: null, lineFilter: null }, "");

    expect(useStore.getState().lineFilter).toEqual(NONE);
  });

  it("leaves the line filter alone for other pages", () => {
    useStore.setState({ lineFilter: OPEN });

    openPlace({ page: "today" }, "");

    expect(useStore.getState().lineFilter).toEqual(OPEN);
  });
});

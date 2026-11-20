import type { LineFilter, Place } from "../api";
import type { Route } from "../state/route";
import { useStore } from "../state/store";

const orUndefined = <T>(value: T | null): T | undefined => value ?? undefined;

/** The route as a link names it (ADR 0087); the Account page carries its line filter when one narrows it. */
export function placeOf(route: Route, lineFilter: LineFilter): Place {
  switch (route.page) {
    case "today":
      return { page: "today" };
    case "subscriptions":
      return { page: "subscriptions", subscriptionId: route.subscriptionId ?? null };
    case "statements":
      return { page: "statements", year: route.year ?? null };
    case "documents":
      return { page: "documents", tab: route.tab ?? null };
    case "statement":
      return { page: "statement", statementId: route.statementId };
    case "other":
      return { page: "other", otherId: route.otherId };
    case "review":
      return { page: "review", lineId: route.lineId ?? null, accountId: route.accountId ?? null };
    case "account": {
      const narrowed = lineFilter.open || lineFilter.conditions.length > 0;
      return { page: "account", accountId: route.accountId, statementId: route.statementId ?? null, lineFilter: narrowed ? lineFilter : null };
    }
    case "year":
      return { page: "year", year: route.year, attention: route.attention ?? null, view: route.view ?? null };
    case "document":
      return { page: "document", documentId: route.documentId, year: route.year };
    case "payslip":
      return { page: "payslip", payslipId: route.payslipId };
    case "log":
      return { page: "log", year: route.year };
    case "archive":
      return { page: "archive", year: route.year };
  }
}

export function routeOf(place: Place): Route {
  switch (place.page) {
    case "today":
      return { page: "today" };
    case "subscriptions":
      return { page: "subscriptions", subscriptionId: orUndefined(place.subscriptionId) };
    case "statements":
      return { page: "statements", year: orUndefined(place.year) };
    case "documents":
      return { page: "documents", tab: orUndefined(place.tab) };
    case "statement":
      return { page: "statement", statementId: place.statementId };
    case "other":
      return { page: "other", otherId: place.otherId };
    case "review":
      return { page: "review", lineId: orUndefined(place.lineId), accountId: orUndefined(place.accountId) };
    case "account":
      return { page: "account", accountId: place.accountId, statementId: orUndefined(place.statementId) };
    case "year":
      return { page: "year", year: place.year, attention: orUndefined(place.attention), view: orUndefined(place.view) };
    case "document":
      return { page: "document", documentId: place.documentId, year: place.year };
    case "payslip":
      return { page: "payslip", payslipId: place.payslipId };
    case "log":
      return { page: "log", year: place.year };
    case "archive":
      return { page: "archive", year: place.year };
  }
}

/** Shows a link's page with the filters it carries. */
export function openPlace(place: Place, filter: string) {
  const store = useStore.getState();
  if (place.page === "account") store.setLineFilter(place.lineFilter ?? { open: false, conditions: [] });
  store.navigate(routeOf(place));
  store.setFilter(filter);
}

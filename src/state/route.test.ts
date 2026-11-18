import { describe, expect, it } from "vitest";
import type { PdfSource } from "../api";
import { HOME, parentOf, pdfSourceOf, sameRoute, SIDEBAR_PAGES, sidebarKey, type Route } from "./route";

describe("pdfSourceOf", () => {
  it.each<[string, Route, PdfSource | null]>([
    ["a document", { page: "document", documentId: "doc-1", year: 2026 }, { kind: "document", id: "doc-1" }],
    ["a statement", { page: "statement", statementId: "st-1" }, { kind: "statement", id: "st-1" }],
    ["a payslip", { page: "payslip", payslipId: "ps-1", year: 2026 }, { kind: "payslip", id: "ps-1" }],
    ["an other document", { page: "other", otherId: "other-1" }, { kind: "other", id: "other-1" }],
    ["today", { page: "today" }, null],
    ["the documents list", { page: "documents", tab: "payslips" }, null],
    ["a year", { page: "year", year: 2026 }, null],
    ["an account", { page: "account", accountId: "acc-1" }, null],
  ])("is the kept PDF of %s", (_name, route, source) => {
    expect(pdfSourceOf(route)).toEqual(source);
  });
});

describe("parentOf", () => {
  it.each<[string, Route, Route | null]>([
    ["a document opened from a year", { page: "document", documentId: "doc-1", year: 2026 }, { page: "year", year: 2026 }],
    ["a document opened from Documents", { page: "document", documentId: "doc-1", year: null }, { page: "documents", tab: "invoices" }],
    ["a payslip", { page: "payslip", payslipId: "ps-1", year: 2026 }, { page: "documents", tab: "payslips" }],
    ["a statement", { page: "statement", statementId: "st-1" }, { page: "documents", tab: "statements" }],
    ["an other document", { page: "other", otherId: "other-1" }, { page: "documents", tab: "other" }],
    ["review", { page: "review" }, { page: "statements" }],
    ["an account", { page: "account", accountId: "acc-1" }, { page: "statements" }],
    ["a year's log", { page: "log", year: 2025 }, { page: "year", year: 2025 }],
    ["a year's archive", { page: "archive", year: 2025 }, { page: "year", year: 2025 }],
    ["today", { page: "today" }, null],
    ["subscriptions", { page: "subscriptions" }, null],
    ["statements", { page: "statements" }, null],
    ["documents", { page: "documents", tab: "payslips" }, null],
    ["a year", { page: "year", year: 2026 }, null],
  ])("is %s's parent page", (_name, route, parent) => {
    expect(parentOf(route)).toEqual(parent);
  });
});

describe("sameRoute", () => {
  it("is true for equal routes", () => {
    expect(sameRoute({ page: "year", year: 2026 }, { page: "year", year: 2026 })).toBe(true);
    expect(sameRoute(HOME, { page: "today" })).toBe(true);
  });

  it.each<[string, Route, Route]>([
    ["another page", { page: "today" }, { page: "review" }],
    ["another year", { page: "year", year: 2026 }, { page: "year", year: 2025 }],
    ["another attention filter", { page: "year", year: 2026, attention: "draft" }, { page: "year", year: 2026 }],
    ["another subscription panel", { page: "subscriptions", subscriptionId: "sub-1" }, { page: "subscriptions" }],
    ["another account", { page: "account", accountId: "acc-1" }, { page: "account", accountId: "acc-2" }],
    ["another tab of Documents", { page: "documents", tab: "payslips" }, { page: "documents", tab: "other" }],
    ["another statement", { page: "statement", statementId: "st-1" }, { page: "statement", statementId: "st-2" }],
    ["another statement scrolled to in an account", { page: "account", accountId: "acc-1", statementId: "st-1" }, { page: "account", accountId: "acc-1" }],
    ["another origin of a document", { page: "document", documentId: "doc-1", year: 2026 }, { page: "document", documentId: "doc-1", year: null }],
  ])("is false for %s", (_name, a, b) => {
    expect(sameRoute(a, b)).toBe(false);
  });

  it("is true for equal routes whose keys come in another order", () => {
    const a = { page: "year", year: 2026, attention: "draft" } as Route;
    const b = { attention: "draft", year: 2026, page: "year" } as Route;

    expect(sameRoute(a, b)).toBe(true);
    expect(sameRoute(b, a)).toBe(true);
  });

  it("treats an undefined key like an absent one", () => {
    const withUndefined: Route = { page: "year", year: 2026, attention: undefined };
    const without: Route = { page: "year", year: 2026 };

    expect(sameRoute(withUndefined, without)).toBe(true);
    expect(sameRoute(without, withUndefined)).toBe(true);
  });

  it("is false when one route has an extra defined key", () => {
    const extra: Route = { page: "year", year: 2026, attention: "draft" };
    const plain: Route = { page: "year", year: 2026 };

    expect(sameRoute(extra, plain)).toBe(false);
    expect(sameRoute(plain, extra)).toBe(false);
  });
});

describe("SIDEBAR_PAGES", () => {
  it.each(Object.entries(SIDEBAR_PAGES))("opens %s as the page its own sidebar row is selected for", (key, route) => {
    expect(sidebarKey(route)).toBe(key);
    expect(parentOf(route)).toBeNull();
  });
});

describe("sidebarKey", () => {
  it.each<[string, Route, string]>([
    ["today", { page: "today" }, "today"],
    ["subscriptions", { page: "subscriptions", subscriptionId: "sub-1" }, "subscriptions"],
    ["statements", { page: "statements" }, "statements"],
    ["documents", { page: "documents" }, "documents"],
    ["review under Accounts", { page: "review" }, "statements"],
    ["an account under Accounts", { page: "account", accountId: "acc-1" }, "statements"],
    ["a year", { page: "year", year: 2026 }, "year:2026"],
    ["a year with an attention filter and a chosen list", { page: "year", year: 2026, attention: "draft", view: "months" }, "year:2026"],
    ["review of a given line under Accounts", { page: "review", lineId: "line-1" }, "statements"],
    ["an account scrolled to a statement under Accounts", { page: "account", accountId: "acc-1", statementId: "st-1" }, "statements"],
    ["accounts of a given year", { page: "statements", year: 2024 }, "statements"],
    ["a year's log under its year", { page: "log", year: 2025 }, "year:2025"],
    ["a year's archive under its year", { page: "archive", year: 2025 }, "year:2025"],
    ["a payslip under Documents", { page: "payslip", payslipId: "ps-1", year: 2026 }, "documents"],
    ["a statement under Documents", { page: "statement", statementId: "st-1" }, "documents"],
    ["an other document under Documents", { page: "other", otherId: "other-1" }, "documents"],
    ["a tab of Documents", { page: "documents", tab: "payslips" }, "documents"],
    ["a document opened from a year under that year", { page: "document", documentId: "doc-1", year: 2026 }, "year:2026"],
    ["a document opened from Documents under Documents", { page: "document", documentId: "doc-1", year: null }, "documents"],
  ])("selects the row for %s", (_name, route, key) => {
    expect(sidebarKey(route)).toBe(key);
  });
});

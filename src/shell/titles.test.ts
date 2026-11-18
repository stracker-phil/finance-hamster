import { describe, expect, it } from "vitest";
import { titleFor } from "./titles";

describe("titleFor", () => {
  it.each([
    ["the tax year", { page: "year", year: 2026 }, { title: "Tax year 2026" }],
    ["the coverage page, called Accounts", { page: "statements" }, { title: "Accounts" }],
    ["a document", { page: "document", documentId: "doc-1", year: 2026 }, { title: "Document" }],
    ["a payslip", { page: "payslip", payslipId: "ps-1", year: 2026 }, { title: "Payslip" }],
    ["a statement", { page: "statement", statementId: "st-1" }, { title: "Statement" }],
    ["an other document", { page: "other", otherId: "other-1" }, { title: "Document" }],
  ] as const)("titles %s without a crumb", (_name, route, title) => {
    expect(titleFor(route)).toEqual(title);
  });
});

import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { archivedDocument, documentGroup, historyEntry, otherView, statementView } from "../test/documents";
import { payslipView } from "../test/payslips";
import { renderWithQuery } from "../test/renderWithQuery";
import { accountLines, lineView, statementGroup } from "../test/statements";
import { reviewQueue } from "../test/review";
import { subscriptionsView } from "../test/subscriptions";
import { step, todayView } from "../test/today";
import { kennzahlView, yearPage } from "../test/year";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { PageBody } from "./PageBody";

const mocked = vi.mocked(api, true);

/** The body as the shell shows it: the route comes from the store. */
function Routed() {
  return <PageBody route={useStore((s) => s.route)} />;
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [] });
  mocked.documentsList.mockResolvedValue([]);
  mocked.yearLog.mockResolvedValue([]);
  mocked.archiveList.mockResolvedValue([]);
});

describe("PageBody", () => {
  it("shows the Today page on the today route", async () => {
    mocked.todayView.mockResolvedValue(todayView({ next: step({ title: "3 invoices need a PDF" }) }));

    renderWithQuery(<PageBody route={{ page: "today" }} />);

    expect(await screen.findByRole("heading", { name: "3 invoices need a PDF" })).toBeTruthy();
  });

  it("shows the PDF preview of the document on a document page", () => {
    renderWithQuery(<PageBody route={{ page: "document", documentId: "d1", year: null }} />);

    expect(mocked.pdfViewPrepare).toHaveBeenCalledWith({ kind: "document", id: "d1" });
  });

  it("shows the Documents page on the documents route", async () => {
    mocked.documentsList.mockResolvedValue([documentGroup()]);

    renderWithQuery(<PageBody route={{ page: "documents" }} />);

    expect(await screen.findByRole("button", { name: /Demo Cloud Ltd/ })).toBeTruthy();
    expect(screen.getByRole("textbox", { name: "Search documents" })).toBeTruthy();
  });

  it.each([
    ["statements", "Import Statement…"],
    ["other", "Add Document…"],
  ] as const)("shows the %s tab of Documents when the route names it", async (tab, action) => {
    renderWithQuery(<PageBody route={{ page: "documents", tab }} />);

    expect(await screen.findByRole("button", { name: action })).toBeTruthy();
  });

  it("shows a statement on the statement route", async () => {
    mocked.statementView.mockResolvedValue(statementView());

    renderWithQuery(<PageBody route={{ page: "statement", statementId: "st-10" }} />);

    expect(await screen.findByRole("heading", { name: "Private · Nr. 010/2026" })).toBeTruthy();
    expect(mocked.statementView).toHaveBeenCalledWith("st-10");
  });

  it("shows an other document on the other route", async () => {
    mocked.otherView.mockResolvedValue(otherView());

    renderWithQuery(<PageBody route={{ page: "other", otherId: "other-1" }} />);

    expect(await screen.findByLabelText("Title")).toHaveProperty("value", "Demo Lease");
    expect(mocked.otherView).toHaveBeenCalledWith("other-1");
  });

  it("shows a payslip on the payslip route", async () => {
    mocked.payslipView.mockResolvedValue(payslipView());

    renderWithQuery(<PageBody route={{ page: "payslip", payslipId: "ps-7" }} />);

    expect(await screen.findByRole("heading", { name: "Payslip July 2026" })).toBeTruthy();
    expect(mocked.payslipView).toHaveBeenCalledWith("ps-7");
  });

  it("shows the lines of an account on the account route", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ id: "acc-2" }));

    renderWithQuery(<PageBody route={{ page: "account", accountId: "acc-2", statementId: "st-1" }} />);

    expect(await screen.findByRole("region", { name: "Nr. 010/2026" })).toBeTruthy();
    expect(mocked.accountLines).toHaveBeenCalledWith("acc-2", "", { open: false, conditions: [] });
  });

  it("shows the Subscriptions page on the subscriptions route", async () => {
    mocked.subscriptionsView.mockResolvedValue(subscriptionsView());

    renderWithQuery(<PageBody route={{ page: "subscriptions" }} />);

    expect(await screen.findByRole("button", { name: /Lumen AI/ })).toBeTruthy();
    expect(screen.getByRole("region", { name: "Overview" })).toBeTruthy();
  });

  it("shows the Review page on the review route", async () => {
    mocked.reviewQueue.mockResolvedValue(reviewQueue());

    renderWithQuery(<PageBody route={{ page: "review" }} />);

    expect(await screen.findByRole("heading", { name: "Example Bookshop" })).toBeTruthy();
  });

  it("shows the Review page narrowed to the batch of the review route", async () => {
    mocked.reviewQueue.mockResolvedValue(reviewQueue());

    renderWithQuery(<PageBody route={{ page: "review", batch: { query: "market", lineFilter: { open: false, conditions: [] } } }} />);

    expect(await screen.findByText("1 filtered line needs your decision")).toBeTruthy();
    expect(mocked.reviewQueue).toHaveBeenCalledWith(null, "market", { open: false, conditions: [] });
  });

  it("shows the Log of the year on the log route", async () => {
    mocked.yearLog.mockResolvedValue([historyEntry({ document: "Example Market" })]);

    renderWithQuery(<PageBody route={{ page: "log", year: 2026 }} />);

    expect(await screen.findByRole("button", { name: "Example Market" })).toBeTruthy();
    expect(mocked.yearLog).toHaveBeenCalledWith(2026, "");
  });

  it("shows the tax year page on the year route", async () => {
    mocked.yearPage.mockResolvedValue(yearPage({ total: "€1,228.40" }));

    renderWithQuery(<PageBody route={{ page: "year", year: 2026 }} />);

    expect(await screen.findByText("€1,228.40")).toBeTruthy();
    expect(screen.getByText("Work costs 2026")).toBeTruthy();
  });

  it("starts another tax year with its hidden categories folded and its default list", async () => {
    const union = kennzahlView({ key: "union", kz: "300", name: "Gewerkschaftsbeiträge", label: "Union dues", examples: null, rows: [], total: "€0.00", hidden: true });
    mocked.yearPage.mockResolvedValue(yearPage({ kennzahlen: [kennzahlView(), union] }));
    useStore.setState({ route: { page: "year", year: 2026 } });
    renderWithQuery(<Routed />);
    await userEvent.click(await screen.findByRole("button", { name: "Show" }));
    expect(screen.getByRole("region", { name: "Union dues" })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Months" }));
    expect(screen.getByRole("button", { name: "Months" }).getAttribute("aria-pressed")).toBe("true");

    act(() => useStore.getState().navigate({ page: "year", year: 2025 }));

    expect(await screen.findByRole("button", { name: "Show" })).toBeTruthy();
    expect(screen.queryByRole("region", { name: "Union dues" })).toBeNull();
    expect(screen.getByRole("button", { name: "Categories" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("drops the open line sheet when another account is shown", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ title: "Example Market" })] })] }));
    useStore.setState({ route: { page: "account", accountId: "acc-1" } });
    renderWithQuery(<Routed />);
    await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));
    expect(await screen.findByRole("dialog", { name: "What is this line?" })).toBeTruthy();

    act(() => useStore.getState().navigate({ page: "account", accountId: "acc-2" }));

    expect(await screen.findByRole("button", { name: "Change Example Market" })).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("drops the open Delete sheet of the Archive when another year is shown", async () => {
    mocked.archiveList.mockResolvedValue([archivedDocument()]);
    useStore.setState({ route: { page: "archive", year: 2026 } });
    renderWithQuery(<Routed />);
    await userEvent.click(await screen.findByRole("button", { name: "Delete…" }));
    expect(screen.getByRole("alertdialog", { name: "Delete Sample Books?" })).toBeTruthy();

    act(() => useStore.getState().navigate({ page: "archive", year: 2025 }));

    expect(await screen.findByRole("button", { name: "Delete…" })).toBeTruthy();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("shows the Archive of the year on the archive route", async () => {
    mocked.archiveList.mockResolvedValue([archivedDocument()]);

    renderWithQuery(<PageBody route={{ page: "archive", year: 2026 }} />);

    expect(await screen.findByText("Sample Books")).toBeTruthy();
    expect(mocked.archiveList).toHaveBeenCalledWith(2026);
  });

  it("shows no PDF preview on a page without a document", async () => {
    renderWithQuery(<PageBody route={{ page: "documents" }} />);

    expect(await screen.findByText("No documents")).toBeTruthy();
    expect(mocked.pdfViewPrepare).not.toHaveBeenCalled();
  });
});

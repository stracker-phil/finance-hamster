import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { renderWithQuery } from "../test/renderWithQuery";
import { ExportSheet } from "./ExportSheet";

const mocked = vi.mocked(api, true);

const exportButton = () => screen.getByRole<HTMLButtonElement>("button", { name: "Export…" });

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [] });
  mocked.yearExportContents.mockResolvedValue({ receipts: 3, missing: 1, payslip: true, others: 1, notes: false });
  mocked.yearExport.mockResolvedValue(true);
});

describe("ExportSheet", () => {
  const summaryBox = () => screen.getByRole<HTMLInputElement>("checkbox", { name: /^Summary/ });
  const documentsBox = () => screen.getByRole<HTMLInputElement>("checkbox", { name: /^Documents/ });
  const othersBox = () => screen.getByRole<HTMLInputElement>("checkbox", { name: /^Other Documents/ });

  it("is titled after the year and offers Summary checked and locked, the rest unchecked", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByRole("dialog", { name: "Export Tax Year 2026" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "What to export" })).toBeTruthy();
    expect(summaryBox().checked).toBe(true);
    expect(summaryBox().disabled).toBe(true);
    expect((await screen.findByRole<HTMLInputElement>("checkbox", { name: /^Documents/ })).checked).toBe(false);
    expect(othersBox().checked).toBe(false);
  });

  it("describes what the documents option adds, from the contents of the year", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByText("3 receipts linked to the Kennzahlen and the L16; 1 missing, each gets a page saying so.")).toBeTruthy();
    expect(mocked.yearExportContents).toHaveBeenCalledWith(2026);
  });

  it("words a year without payslip or gaps by its receipts alone", async () => {
    mocked.yearExportContents.mockResolvedValue({ receipts: 1, missing: 0, payslip: false, others: 0, notes: false });
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByText("1 receipt linked to the Kennzahlen.")).toBeTruthy();
  });

  it("describes the other documents set for the year", async () => {
    mocked.yearExportContents.mockResolvedValue({ receipts: 3, missing: 0, payslip: true, others: 2, notes: false });
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByText("2 documents set for this tax year.")).toBeTruthy();
  });

  it("hides Other Documents when the year has none", async () => {
    mocked.yearExportContents.mockResolvedValue({ receipts: 3, missing: 0, payslip: true, others: 0, notes: false });
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await screen.findByText(/^3 receipts linked/);
    expect(screen.queryByRole("checkbox", { name: /^Other Documents/ })).toBeNull();
  });

  it("hides Notes when the year has none", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await screen.findByText(/^3 receipts linked/);
    expect(screen.queryByRole("checkbox", { name: /^Notes/ })).toBeNull();
  });

  it("offers Notes with its hint, unchecked, when the year has notes", async () => {
    mocked.yearExportContents.mockResolvedValue({ receipts: 3, missing: 1, payslip: true, others: 1, notes: true });
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect((await screen.findByRole<HTMLInputElement>("checkbox", { name: /^Notes/ })).checked).toBe(false);
    expect(screen.getByText("Your notes on this tax year on the cover; whatever follows a line (---) as the last pages.")).toBeTruthy();
  });

  it("exports the summary with the notes when only the Notes box is checked", async () => {
    mocked.yearExportContents.mockResolvedValue({ receipts: 3, missing: 1, payslip: true, others: 1, notes: true });
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await userEvent.click(await screen.findByRole("checkbox", { name: /^Notes/ }));
    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(mocked.yearExport).toHaveBeenCalledWith(2026, { receipts: false, others: false, notes: true }));
  });

  it("exports the summary alone, toasts and closes when it was saved", async () => {
    const onClose = vi.fn();
    renderWithQuery(<ExportSheet year={2026} onClose={onClose} />);
    await screen.findByText(/^3 receipts linked/);

    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(mocked.yearExport).toHaveBeenCalledWith(2026, { receipts: false, others: false, notes: false });
    expect(useStore.getState().toasts).toMatchObject([{ kind: "success", message: "Exported Tax Year 2026" }]);
  });

  it.each([
    ["the summary with the other documents", /^Other Documents/, { receipts: false, others: true, notes: false }],
    ["the summary with the documents", /^Documents/, { receipts: true, others: false, notes: false }],
  ])("exports %s when only that box is checked", async (_name, box, parts) => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await userEvent.click(await screen.findByRole("checkbox", { name: box }));
    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(mocked.yearExport).toHaveBeenCalledWith(2026, parts));
  });

  it("exports the summary with both the documents and the other documents when both are checked", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await userEvent.click(await screen.findByRole("checkbox", { name: /^Other Documents/ }));
    await userEvent.click(documentsBox());
    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(mocked.yearExport).toHaveBeenCalledWith(2026, { receipts: true, others: true, notes: false }));
  });

  it("leaves a part out again when its box is unchecked", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await userEvent.click(await screen.findByRole("checkbox", { name: /^Documents/ }));
    await userEvent.click(documentsBox());
    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(mocked.yearExport).toHaveBeenCalledWith(2026, { receipts: false, others: false, notes: false }));
  });

  it("stays open without a toast and enables the button again when the save dialog is cancelled", async () => {
    mocked.yearExport.mockResolvedValue(false);
    const onClose = vi.fn();
    renderWithQuery(<ExportSheet year={2026} onClose={onClose} />);

    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(mocked.yearExport).toHaveBeenCalled());
    await vi.waitFor(() => expect(exportButton().disabled).toBe(false));
    expect(onClose).not.toHaveBeenCalled();
    expect(useStore.getState().toasts).toEqual([]);
  });

  it("shows a failed export in the alert, stays open and enables the button again", async () => {
    mocked.yearExport.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    const onClose = vi.fn();
    renderWithQuery(<ExportSheet year={2026} onClose={onClose} />);

    await userEvent.click(exportButton());

    expect((await screen.findByRole("alert")).textContent).toBe("Disk full");
    expect(exportButton().disabled).toBe(false);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes without exporting when Cancel is pressed", async () => {
    const onClose = vi.fn();
    renderWithQuery(<ExportSheet year={2026} onClose={onClose} />);

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onClose).toHaveBeenCalled();
    expect(mocked.yearExport).not.toHaveBeenCalled();
  });
});

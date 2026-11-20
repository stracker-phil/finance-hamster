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
  mocked.yearExportContents.mockResolvedValue({ receipts: 3, missing: 1, payslip: true, others: 1 });
  mocked.yearExport.mockResolvedValue(true);
});

describe("ExportSheet", () => {
  it("is titled after the year and offers Summary as the default choice", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByRole("dialog", { name: "Export Tax Year 2026" })).toBeTruthy();
    const group = screen.getByRole("radiogroup", { name: "What to export" });
    expect(group).toBeTruthy();
    expect(screen.getByRole<HTMLInputElement>("radio", { name: /^Summary(?! and Documents)/ }).checked).toBe(true);
    expect(screen.getByRole<HTMLInputElement>("radio", { name: /^Summary and Documents/ }).checked).toBe(false);
  });

  it("describes what the documents option adds, from the contents of the year", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByText("Plus 3 receipts, the L16, 1 attached document; 1 missing, each gets a page saying so.")).toBeTruthy();
    expect(mocked.yearExportContents).toHaveBeenCalledWith(2026);
  });

  it("words a year without payslip, attachments or gaps by its receipts alone", async () => {
    mocked.yearExportContents.mockResolvedValue({ receipts: 1, missing: 0, payslip: false, others: 0 });
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    expect(await screen.findByText("Plus 1 receipt.")).toBeTruthy();
  });

  it("exports the summary alone, toasts and closes when it was saved", async () => {
    const onClose = vi.fn();
    renderWithQuery(<ExportSheet year={2026} onClose={onClose} />);

    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(mocked.yearExport).toHaveBeenCalledWith(2026, false);
    expect(useStore.getState().toasts).toMatchObject([{ kind: "success", message: "Exported Tax Year 2026" }]);
  });

  it("exports with the documents when that choice is picked", async () => {
    renderWithQuery(<ExportSheet year={2026} onClose={() => {}} />);

    await userEvent.click(screen.getByRole("radio", { name: /^Summary and Documents/ }));
    await userEvent.click(exportButton());

    await vi.waitFor(() => expect(mocked.yearExport).toHaveBeenCalledWith(2026, true));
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

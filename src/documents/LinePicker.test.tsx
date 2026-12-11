import { QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { DOCUMENT_LINES_KEY } from "../queries/documents";
import { Modal } from "../components/Modal";
import { createQueryClient } from "../queries/queryClient";
import { lineChoice } from "../test/documents";
import { PdfCoversProbe } from "../test/PdfCoversProbe";
import { renderWithQuery } from "../test/renderWithQuery";
import { LinePicker } from "./LinePicker";

const mocked = vi.mocked(api, true);

const renderPicker = (year: number | null = 2026, linked: string[] = []) => {
  const onToggle = vi.fn();
  const onClose = vi.fn();
  const client = createQueryClient();
  render(
    <QueryClientProvider client={client}>
      <p>Outside</p>
      <LinePicker documentId="doc-1" year={year} linked={linked} onToggle={onToggle} onClose={onClose} />
    </QueryClientProvider>,
  );
  const refetch = () => client.invalidateQueries({ queryKey: DOCUMENT_LINES_KEY });
  return { onToggle, onClose, refetch };
};

beforeEach(() => {
  vi.clearAllMocks();
  mocked.documentLineOptions.mockResolvedValue([lineChoice(), lineChoice({ id: "line-2", title: "Example Market", detail: "Business · Mon, 9 Nov · EUR 12.00", amount: "−€12.00" })]);
});

describe("LinePicker", () => {
  it("lists the likely bank lines with detail and amount", async () => {
    renderPicker();

    expect(await screen.findByRole("option", { name: /Demo Cloud Ltd/ })).toBeTruthy();
    expect(screen.getByRole("dialog", { name: "Link a bank line" })).toBeTruthy();
    expect(screen.getByText("Business · Mon, 9 Nov · EUR 12.00")).toBeTruthy();
    expect(screen.getByText("−€12.00")).toBeTruthy();
  });

  it("names the document's year in the search field", async () => {
    renderPicker(2026);

    expect(await screen.findByRole("textbox", { name: "Search bank lines of 2026" })).toBeTruthy();
  });

  it("names no year in the search field when the document has none", async () => {
    renderPicker(null);

    expect(await screen.findByRole("textbox", { name: "Search bank lines" })).toBeTruthy();
  });

  it("searches the bank lines with the typed text", async () => {
    renderPicker();
    await screen.findByRole("option", { name: /Demo Cloud Ltd/ });
    mocked.documentLineOptions.mockResolvedValue([lineChoice({ id: "line-2", title: "Example Market" })]);

    await userEvent.type(screen.getByRole("textbox", { name: "Search bank lines of 2026" }), "market");

    expect(mocked.documentLineOptions).toHaveBeenLastCalledWith("doc-1", "market");
    expect(await screen.findByRole("option", { name: /Example Market/ })).toBeTruthy();
    expect(screen.queryByRole("option", { name: /Demo Cloud Ltd/ })).toBeNull();
  });

  it("lets clicks on the PDF preview through while open and sends the uncovered state once closed", async () => {
    function Host() {
      const [shown, setShown] = useState(true);
      return (
        <>
          <PdfCoversProbe />
          {shown && <LinePicker documentId="doc-1" year={2026} linked={[]} onToggle={() => {}} onClose={() => setShown(false)} />}
        </>
      );
    }
    renderWithQuery(<Host />);
    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ hidden: false, clickThrough: true })));

    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: false, holes: [], clickThrough: false }));
  });

  it("keeps the preview hidden under a sheet while open and closes alone on Escape, leaving the sheet", async () => {
    function Host() {
      const [picking, setPicking] = useState(false);
      return (
        <>
          <PdfCoversProbe />
          <Modal onClose={() => {}} labelledBy="title">
            <h2 id="title">Sheet</h2>
            <button onClick={() => setPicking(true)}>Link a line</button>
            {picking &&<LinePicker documentId="doc-1" year={2026} linked={[]} onToggle={() => {}} onClose={() => setPicking(false)} />}
          </Modal>
        </>
      );
    }
    renderWithQuery(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Link a line" }));
    await screen.findByRole("dialog", { name: "Link a bank line" });
    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ hidden: true, clickThrough: true })));

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Link a bank line" })).toBeNull();
    expect(screen.getByRole("dialog", { name: "Sheet" })).toBeTruthy();
    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: true, holes: [], clickThrough: false }));
  });

  it("links a clicked line, checks it and stays open; clicking again unlinks it", async () => {
    const { onToggle, onClose } = renderPicker();
    const row = await screen.findByRole("option", { name: /Example Market/ });
    expect(row.getAttribute("aria-selected")).toBe("false");

    await userEvent.click(row);
    expect(onToggle).toHaveBeenLastCalledWith("line-2", true);
    expect(row.getAttribute("aria-selected")).toBe("true");
    expect(onClose).not.toHaveBeenCalled();

    await userEvent.click(row);
    expect(onToggle).toHaveBeenLastCalledWith("line-2", false);
    expect(row.getAttribute("aria-selected")).toBe("false");
    expect(onClose).not.toHaveBeenCalled();
  });

  it("lets several lines be checked in a row", async () => {
    const { onToggle } = renderPicker();

    await userEvent.click(await screen.findByRole("option", { name: /Demo Cloud Ltd/ }));
    await userEvent.click(screen.getByRole("option", { name: /Example Market/ }));

    expect(screen.getAllByRole("option").map((o) => o.getAttribute("aria-selected"))).toEqual(["true", "true"]);
    expect(screen.getByRole("listbox").getAttribute("aria-multiselectable")).toBe("true");
    expect(onToggle).toHaveBeenCalledWith("line-1", true);
    expect(onToggle).toHaveBeenCalledWith("line-2", true);
  });

  it("starts with the already linked lines checked", async () => {
    renderPicker(2026, ["line-2"]);

    expect((await screen.findByRole("option", { name: /Example Market/ })).getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("option", { name: /Demo Cloud Ltd/ }).getAttribute("aria-selected")).toBe("false");
  });

  it("keeps a linked line in its place when it is no longer offered, and appends new offers", async () => {
    const { refetch } = renderPicker();
    await userEvent.click(await screen.findByRole("option", { name: /Demo Cloud Ltd/ }));
    mocked.documentLineOptions.mockResolvedValue([lineChoice({ id: "line-2", title: "Example Market" }), lineChoice({ id: "line-3", title: "Sample Shop" })]);

    await refetch();

    await screen.findByRole("option", { name: /Sample Shop/ });
    const options = screen.getAllByRole("option");
    expect(options).toHaveLength(3);
    expect(options[0].textContent).toMatch(/Demo Cloud Ltd/);
    expect(options[0].getAttribute("aria-selected")).toBe("true");
    expect(options[1].textContent).toMatch(/Example Market/);
    expect(options[2].textContent).toMatch(/Sample Shop/);
  });

  it("drops an unlinked line that is no longer offered", async () => {
    const { refetch } = renderPicker();
    const row = await screen.findByRole("option", { name: /Demo Cloud Ltd/ });
    mocked.documentLineOptions.mockResolvedValue([lineChoice({ id: "line-2", title: "Example Market" })]);

    await refetch();

    await waitFor(() => expect(screen.queryByRole("option", { name: /Demo Cloud Ltd/ })).toBeNull());
    expect(row.isConnected).toBe(false);
  });

  it("closes on Escape", async () => {
    const { onClose } = renderPicker();
    await screen.findByRole("option", { name: /Demo Cloud Ltd/ });

    await userEvent.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalled();
  });

  it("closes on Enter in the search field", async () => {
    const { onClose } = renderPicker();
    await screen.findByRole("option", { name: /Demo Cloud Ltd/ });

    await userEvent.type(screen.getByRole("textbox", { name: "Search bank lines of 2026" }), "{Enter}");

    expect(onClose).toHaveBeenCalled();
  });

  it("stays open on Enter that confirms an IME composition", async () => {
    const { onClose } = renderPicker();
    await screen.findByRole("option", { name: /Demo Cloud Ltd/ });

    fireEvent.keyDown(screen.getByRole("textbox", { name: "Search bank lines of 2026" }), { key: "Enter", isComposing: true });

    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes with the Done button and explains that lines are clicked to link or unlink", async () => {
    const { onClose } = renderPicker();
    await screen.findByRole("option", { name: /Demo Cloud Ltd/ });
    expect(screen.getByText("Click lines to link or unlink them.")).toBeTruthy();

    await userEvent.click(screen.getByRole("button", { name: "Done" }));

    expect(onClose).toHaveBeenCalled();
  });

  it("closes on a press outside, not on one inside", async () => {
    const { onClose } = renderPicker();
    await screen.findByRole("option", { name: /Demo Cloud Ltd/ });

    await userEvent.click(screen.getByRole("textbox", { name: "Search bank lines of 2026" }));
    expect(onClose).not.toHaveBeenCalled();

    await userEvent.click(screen.getByText("Outside"));
    expect(onClose).toHaveBeenCalled();
  });

  it("asks to search when no bank line is likely", async () => {
    mocked.documentLineOptions.mockResolvedValue([]);
    renderPicker();

    expect(await screen.findByText("No likely bank line; search to find one")).toBeTruthy();
  });

  it("says no bank line matches when a search finds none", async () => {
    mocked.documentLineOptions.mockResolvedValue([]);
    renderPicker();
    await screen.findByText("No likely bank line; search to find one");

    await userEvent.type(screen.getByRole("textbox", { name: "Search bank lines of 2026" }), "zzz");

    expect(await screen.findByText("No bank line matches")).toBeTruthy();
  });
});

import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { YEAR_KEY } from "../queries/year";
import { useStore } from "../state/store";
import { renderWithQuery } from "../test/renderWithQuery";
import { kennzahlView, yearPage } from "../test/year";
import { AddButton, AddEntry } from "./AddEntry";

const mocked = vi.mocked(api, true);

const item = { key: "other", kz: "722", label: "Other costs", add: "amount" } as const;

/** The row opens from a loaded year page, as on the page itself, so its entry date is already cached. */
function renderEntry(ui: ReactElement) {
  const client = createQueryClient();
  client.setQueryData([...YEAR_KEY, 2026, ""], yearPage({ entryDate: "2026-11-05" }));
  return render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [], filter: "", addPreview: null });
  mocked.yearEntryAdd.mockResolvedValue("Add Example Desk Lamp");
  mocked.yearPage.mockResolvedValue(yearPage({ entryDate: "2026-11-05" }));
});

describe("AddEntry", () => {
  it.each([
    ["amount", "Add an amount to Other costs"],
    ["trip", "Add a trip to Other costs"],
  ] as const)("names its %s group after the item's label", (add, name) => {
    renderWithQuery(<AddEntry year={2026} item={{ ...item, add }} onDone={() => {}} />);

    expect(screen.getByRole("group", { name })).toBeTruthy();
  });

  it.each([
    ["amount", "Amount", "decimal"],
    ["trip", "Kilometres", "numeric"],
  ] as const)("asks the %s for the matching keyboard", (add, name, mode) => {
    renderWithQuery(<AddEntry year={2026} item={{ ...item, add, rate: "€0.50 per km" }} onDone={() => {}} />);

    expect(screen.getByRole("textbox", { name }).getAttribute("inputmode")).toBe(mode);
  });

  it("starts on the entry date of the year page", () => {
    renderEntry(<AddEntry year={2026} item={item} onDone={() => {}} />);

    expect(screen.getByLabelText<HTMLInputElement>("Date").value).toBe("2026-11-05");
  });

  it("sends the typed amount with the chosen PDF's token and closes", async () => {
    mocked.yearEvidenceChoose.mockResolvedValue({ token: "token-1", fileName: "lamp.pdf" });
    const onDone = vi.fn();
    renderEntry(<AddEntry year={2026} item={item} onDone={onDone} />);

    await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Desk lamp");
    await userEvent.type(screen.getByRole("textbox", { name: "Amount" }), "29,90");
    await userEvent.click(screen.getByRole("button", { name: "PDF…" }));
    await screen.findByRole("button", { name: "lamp.pdf" });
    await userEvent.click(screen.getByRole("button", { name: "Add" }));

    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(mocked.yearEntryAdd).toHaveBeenCalledWith(2026, { kind: "amount", itemKey: "other", date: "2026-11-05", amount: "29,90", text: "Desk lamp", evidence: "token-1" });
  });

  it("shows the rejection under the row and does not close", async () => {
    mocked.yearEntryAdd.mockRejectedValue({ kind: "invalid_input", message: "Enter an amount", code: null });
    const onDone = vi.fn();
    renderWithQuery(<AddEntry year={2026} item={item} onDone={onDone} />);

    await userEvent.click(screen.getByRole("button", { name: "Add" }));

    expect((await screen.findByRole("alert")).textContent).toBe("Enter an amount");
    expect(onDone).not.toHaveBeenCalled();
  });

  it("adds one entry when Return is pressed on the focused Add button", async () => {
    const onDone = vi.fn();
    renderEntry(<AddEntry year={2026} item={item} onDone={onDone} />);
    screen.getByRole("button", { name: "Add" }).focus();

    await userEvent.keyboard("{Enter}");

    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(mocked.yearEntryAdd.mock.calls).toHaveLength(1);
  });

  it("adds no entry when Return is pressed on the PDF button, which only chooses the file", async () => {
    mocked.yearEvidenceChoose.mockResolvedValue(null);
    renderEntry(<AddEntry year={2026} item={item} onDone={() => {}} />);
    screen.getByRole("button", { name: "PDF…" }).focus();

    await userEvent.keyboard("{Enter}");

    await vi.waitFor(() => expect(mocked.yearEvidenceChoose).toHaveBeenCalled());
    expect(mocked.yearEntryAdd).not.toHaveBeenCalled();
  });

  it("adds the entry when Return is pressed in a text field", async () => {
    renderEntry(<AddEntry year={2026} item={item} onDone={() => {}} />);

    await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Desk lamp{Enter}");

    await vi.waitFor(() => expect(mocked.yearEntryAdd).toHaveBeenCalledWith(2026, expect.objectContaining({ kind: "amount", text: "Desk lamp" })));
    expect(mocked.yearEntryAdd.mock.calls).toHaveLength(1);
  });

  it("adds nothing when Return confirms an input method's composition in a text field", async () => {
    renderEntry(<AddEntry year={2026} item={item} onDone={() => {}} />);
    await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Desk lamp");

    fireEvent.keyDown(screen.getByRole("textbox", { name: "Note" }), { key: "Enter", isComposing: true });

    expect(mocked.yearEntryAdd).not.toHaveBeenCalled();
  });

  it("disables Add while the entry is being added and enables it again, with the message, after a failure", async () => {
    let fail!: (reason: unknown) => void;
    mocked.yearEntryAdd.mockImplementation(() => new Promise<string>((_resolve, reject) => (fail = reject)));
    renderEntry(<AddEntry year={2026} item={item} onDone={() => {}} />);

    await userEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Add" }).disabled).toBe(true);

    await act(async () => fail({ kind: "invalid_input", message: "Enter an amount", code: null }));

    expect((await screen.findByRole("alert")).textContent).toBe("Enter an amount");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Add" }).disabled).toBe(false);
  });

  it("closes on Escape without adding", async () => {
    const onDone = vi.fn();
    renderWithQuery(<AddEntry year={2026} item={item} onDone={onDone} />);

    await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Desk lamp{Escape}");

    expect(onDone).toHaveBeenCalled();
    expect(mocked.yearEntryAdd).not.toHaveBeenCalled();
  });
});

describe("AddButton", () => {
  it("starts the add flow on the item's key for a document item", async () => {
    renderWithQuery(<AddButton item={kennzahlView({ key: "720", add: "document" })} adding={false} onToggle={() => {}} />);

    await userEvent.click(screen.getByRole("button", { name: "+ Document" }));

    expect(mocked.documentAddChoose).toHaveBeenCalledWith(null, "720");
  });

  it("toggles the inline row for an amount item", async () => {
    const onToggle = vi.fn();
    renderWithQuery(<AddButton item={kennzahlView({ add: "amount" })} adding onToggle={onToggle} />);

    const button = screen.getByRole("button", { name: "+ Amount" });
    expect(button.getAttribute("aria-expanded")).toBe("true");
    await userEvent.click(button);

    expect(onToggle).toHaveBeenCalled();
    expect(mocked.documentAddChoose).not.toHaveBeenCalled();
  });

  it.each([
    ["has nothing to add", { add: null }],
    ["is reported", { add: "amount", reported: true }],
  ] as const)("renders nothing for an item that %s", (_why, patch) => {
    renderWithQuery(<AddButton item={kennzahlView(patch)} adding={false} onToggle={() => {}} />);

    expect(screen.queryByRole("button")).toBeNull();
  });
});

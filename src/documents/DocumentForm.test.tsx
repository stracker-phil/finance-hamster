import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { depreciationView, documentView, estimate, lineChoice } from "../test/documents";
import { choose, popUpValue, withMenus } from "../test/popup";
import { renderWithQuery } from "../test/renderWithQuery";
import { DocumentForm } from "./DocumentForm";

const mocked = vi.mocked(api, true);

const onExclude = vi.fn();
const renderForm = (patch: Parameters<typeof documentView>[0] = {}) => renderWithQuery(withMenus(<DocumentForm doc={documentView(patch)} onExclude={onExclude} />));
const typeInto = async (label: string, text: string) => {
  const field = screen.getByLabelText(label);
  await userEvent.clear(field);
  await userEvent.type(field, text);
};
const unpaid = { paidFromLines: false, paid: null, paidText: null, lines: [] };

beforeEach(() => {
  vi.clearAllMocks();
  mocked.documentStep.mockResolvedValue("Finished Demo Cloud Ltd");
  useStore.setState({ toasts: [], pdfCovers: [] });
  mocked.documentEdit.mockResolvedValue(null);
  mocked.documentLineOptions.mockResolvedValue([]);
});

describe("DocumentForm", () => {
  describe("status", () => {
    it("lists the missing facts", () => {
      renderForm({ missing: ["payment date", "vendor"] });

      expect(screen.getByText("Missing: payment date, vendor")).toBeTruthy();
    });

    it("says every required fact is set when nothing is missing", () => {
      renderForm({ missing: [] });

      expect(screen.getByText("Every required fact is set")).toBeTruthy();
    });
  });

  describe("payment date", () => {
    it("saves a changed date when the field is left", () => {
      renderForm();
      const field = screen.getByLabelText("Date");

      fireEvent.change(field, { target: { value: "2026-11-12" } });
      expect(mocked.documentEdit).not.toHaveBeenCalled();
      fireEvent.blur(field);

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "payDate", value: "2026-11-12" });
    });

    it("saves a changed date on Enter", () => {
      renderForm();
      const field = screen.getByLabelText("Date");
      field.focus();

      fireEvent.change(field, { target: { value: "2026-11-12" } });
      fireEvent.keyDown(field, { key: "Enter" });

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "payDate", value: "2026-11-12" });
    });

    it("saves null when the date is cleared and the field is left", () => {
      renderForm();
      const field = screen.getByLabelText("Date");

      fireEvent.change(field, { target: { value: "" } });
      fireEvent.blur(field);

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "payDate", value: null });
    });

    it("saves nothing when the field is left unchanged", () => {
      renderForm();

      fireEvent.blur(screen.getByLabelText("Date"));

      expect(mocked.documentEdit).not.toHaveBeenCalled();
    });

    it("names the tax year of the date", () => {
      renderForm({ year: 2026 });

      expect(screen.getByText("Tax year 2026")).toBeTruthy();
    });

    it("names no tax year while there is no date", () => {
      renderForm({ payDate: null, year: null });

      expect(screen.queryByText(/^Tax year/)).toBeNull();
    });
  });

  describe("bank lines", () => {
    it("lists the linked line with its day, title and amount", () => {
      renderForm();

      const item = within(screen.getByRole("list", { name: "Bank line" })).getByRole("listitem");
      expect(within(item).getByText("10 Nov 2026")).toBeTruthy();
      expect(within(item).getByText("Demo Cloud Ltd")).toBeTruthy();
      expect(within(item).getByText("−€121.23")).toBeTruthy();
      expect(item.getAttribute("title")).toBe("Demo Cloud Ltd · Business · Tue, 10 Nov · USD 129.00");
    });

    it("lists several linked lines in order and unlinks the chosen one", async () => {
      renderForm({
        lines: [
          lineChoice({ id: "line-1", title: "Demo Cloud Ltd", day: "10 Nov 2026", amount: "−€121.23" }),
          lineChoice({ id: "line-2", title: "Example Market", day: "12 Nov 2026", amount: "−€20.00" }),
          lineChoice({ id: "line-3", title: "Sample Hosting", day: "15 Nov 2026", amount: "−€5.50" }),
        ],
      });

      const items = within(screen.getByRole("list", { name: "Bank line" })).getAllByRole("listitem");
      expect(items.map((li) => li.textContent)).toEqual(["10 Nov 2026Demo Cloud Ltd−€121.23", "12 Nov 2026Example Market−€20.00", "15 Nov 2026Sample Hosting−€5.50"]);

      await userEvent.click(within(items[1]).getByRole("button", { name: "Unlink Example Market" }));

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "unlink", line: "line-2" });
    });

    it("shows no list without linked lines", () => {
      renderForm({ lines: [] });

      expect(screen.queryByRole("list", { name: "Bank line" })).toBeNull();
    });

    it("unlinks a line", async () => {
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Unlink Demo Cloud Ltd" }));

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "unlink", line: "line-1" });
    });

    it("offers Link a Bank Line… without lines and Link Another… with one", () => {
      const { unmount } = renderForm({ lines: [] });
      expect(screen.getByRole("button", { name: "Link a Bank Line…" })).toBeTruthy();
      unmount();

      renderForm();
      expect(screen.getByRole("button", { name: "Link Another…" })).toBeTruthy();
    });

    it("shows a refused link under the lines, with no toast", async () => {
      mocked.documentEdit.mockRejectedValue({ kind: "invalid_input", message: "x", code: null, field: { path: "document.lines", message: "This line is linked to another document" } });
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Unlink Demo Cloud Ltd" }));

      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toBe("This line is linked to another document");
      expect(screen.getAllByRole("alert")).toHaveLength(1);
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("links the chosen line from the picker and keeps it open", async () => {
      mocked.documentLineOptions.mockResolvedValue([lineChoice({ id: "line-9", title: "Example Market" })]);
      renderForm({ lines: [] });
      await userEvent.click(screen.getByRole("button", { name: "Link a Bank Line…" }));

      await userEvent.click(await screen.findByRole("option", { name: /Example Market/ }));

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "link", line: "line-9" });
      expect(screen.getByRole("dialog", { name: "Link a bank line" })).toBeTruthy();
    });

    it("unlinks a checked line when it is clicked again in the picker", async () => {
      mocked.documentLineOptions.mockResolvedValue([lineChoice({ id: "line-9", title: "Example Market" })]);
      renderForm({ lines: [] });
      await userEvent.click(screen.getByRole("button", { name: "Link a Bank Line…" }));
      const row = await screen.findByRole("option", { name: /Example Market/ });
      await userEvent.click(row);

      await userEvent.click(row);

      expect(mocked.documentEdit).toHaveBeenLastCalledWith("doc-1", { field: "unlink", line: "line-9" });
      expect(row.getAttribute("aria-selected")).toBe("false");
    });
  });

  describe("every save", () => {
    it.each([
      ["a changed vendor", async () => typeInto("Vendor", "Example Market").then(() => userEvent.tab())],
      ["an unlinked line", () => userEvent.click(screen.getByRole("button", { name: "Unlink Demo Cloud Ltd" }))],
      ["a chosen item", () => choose(userEvent, "Item", "KZ 720 · Training")],
      ["a typed note", async () => userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Training").then(() => userEvent.tab())],
    ])("says what changed with Undo after %s", async (_name, act) => {
      mocked.documentEdit.mockResolvedValue("Change Demo Cloud Ltd");
      renderForm();

      await act();

      await waitFor(() => expect(useStore.getState().toasts).toHaveLength(1));
      expect(useStore.getState().toasts[0]).toMatchObject({ kind: "success", message: "Change Demo Cloud Ltd", action: { label: "Undo" } });
    });

    it("shows no toast when Rust returns no label", async () => {
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Unlink Demo Cloud Ltd" }));

      await waitFor(() => expect(mocked.documentEdit).toHaveBeenCalled());
      expect(useStore.getState().toasts).toEqual([]);
    });
  });

  describe("paid", () => {
    it("shows the amount of the linked line, which cannot be typed", () => {
      renderForm();

      expect(screen.getByText("€121.23", { selector: ".doc-form__amount" })).toBeTruthy();
      expect(screen.queryByLabelText("Paid")).toBeNull();
      expect(screen.queryByText(/^from the bank line/)).toBeNull();
    });

    it("counts the one linked line under the label", () => {
      renderForm();

      expect(screen.getByText("(1 bank line)")).toBeTruthy();
    });

    it("counts the lines in the plural when several are linked", () => {
      renderForm({ lines: Array.from({ length: 11 }, (_, i) => lineChoice({ id: `line-${i}` })) });

      expect(screen.getByText("(11 bank lines)")).toBeTruthy();
    });

    it("shows no count when the amount is typed", () => {
      renderForm(unpaid);

      expect(screen.queryByText(/^\(\d+ bank lines?\)$/)).toBeNull();
    });

    it("shows what Rust says an empty field stands for", () => {
      renderForm({ ...unpaid, paidPlaceholder: "129.00" });

      expect(screen.getByLabelText<HTMLInputElement>("Paid").placeholder).toBe("129.00");
    });

    it("shows the field error under the amount and keeps the typed text", async () => {
      mocked.documentEdit.mockRejectedValue({ kind: "invalid_input", message: "x", code: null, field: { path: "document.paid", message: "Not an amount" } });
      renderForm(unpaid);

      await userEvent.type(screen.getByLabelText("Paid"), "abc");
      await userEvent.tab();

      expect((await screen.findByRole("alert")).textContent).toBe("Not an amount");
      expect(screen.getByLabelText<HTMLInputElement>("Paid").value).toBe("abc");
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("saves the typed amount when the field loses focus", async () => {
      renderForm(unpaid);

      await userEvent.type(screen.getByLabelText("Paid"), "12.50");
      await userEvent.tab();

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "paid", value: "12.50" });
    });

    it("saves the typed amount on Enter", async () => {
      renderForm(unpaid);

      await userEvent.type(screen.getByLabelText("Paid"), "12.50{Enter}");

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "paid", value: "12.50" });
    });

    it("saves null when the amount is emptied", async () => {
      renderForm({ ...unpaid, paidText: "12.50" });

      await userEvent.clear(screen.getByLabelText("Paid"));
      await userEvent.tab();

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "paid", value: null });
    });

    it("saves nothing when the field is left unchanged", async () => {
      renderForm({ ...unpaid, paidText: "12.50" });

      await userEvent.click(screen.getByLabelText("Paid"));
      await userEvent.tab();

      expect(mocked.documentEdit).not.toHaveBeenCalled();
    });
  });

  describe("vendor", () => {
    it("saves the typed vendor when the field loses focus", async () => {
      renderForm();

      await typeInto("Vendor", "Example Market");
      await userEvent.tab();

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "vendor", name: "Example Market" });
    });

    it("suggests the known vendors", () => {
      renderForm();

      const options = Array.from((screen.getByLabelText<HTMLInputElement>("Vendor").list as HTMLDataListElement).options).map((o) => o.value);
      expect(options).toEqual(["Demo Cloud Ltd", "Example Market"]);
    });

    it("shows a field error under the vendor field", async () => {
      mocked.documentEdit.mockRejectedValue({ kind: "invalid_input", message: "document.vendor: Name is too long", code: null, field: { path: "document.vendor", message: "Name is too long" } });
      renderForm();

      await typeInto("Vendor", "Example Market");
      await userEvent.tab();

      expect((await screen.findByRole("alert")).textContent).toBe("Name is too long");
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("clears the field error once a later save succeeds", async () => {
      mocked.documentEdit.mockRejectedValueOnce({ kind: "invalid_input", message: "x", code: null, field: { path: "document.vendor", message: "Name is too long" } });
      renderForm();
      await typeInto("Vendor", "Example Market");
      await userEvent.tab();
      await screen.findByRole("alert");

      await typeInto("Vendor", "Example");
      await userEvent.tab();

      await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    });

    it("toasts an error that belongs to no field", async () => {
      mocked.documentEdit.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderForm();

      await typeInto("Vendor", "Example Market");
      await userEvent.tab();

      await waitFor(() => expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["error", "Disk full"]]));
      expect(screen.queryByRole("alert")).toBeNull();
    });
  });

  describe("item", () => {
    it("is disabled and says there are no rules while the year has no items", () => {
      renderForm({ items: [], itemKey: null, estimate: null });

      expect(screen.getByRole("button", { name: "Item" })).toBeDisabled();
      expect(popUpValue("Item")).toBe("No rules for this year yet");
    });

    it("is enabled without a payment date when there are items to choose from", () => {
      renderForm({ payDate: null, year: null, itemKey: null, estimate: null });

      expect(screen.getByRole("button", { name: "Item" })).toBeEnabled();
      expect(popUpValue("Item")).toBe("Choose an item");
    });

    it("shows the current item, and the empty choice as Choose an item", () => {
      const { unmount } = renderForm();
      expect(popUpValue("Item")).toBe("KZ 169 · Digital work equipment");
      unmount();

      renderForm({ itemKey: null });
      expect(popUpValue("Item")).toBe("Choose an item");
    });

    it("saves the chosen item", async () => {
      renderForm();

      await choose(userEvent, "Item", "KZ 720 · Training");

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "item", key: "kz-720" });
    });

    it("saves null when the empty choice is picked", async () => {
      renderForm();

      await choose(userEvent, "Item", "Choose an item");

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "item", key: null });
    });

    it("saves nothing when the current item is chosen again", async () => {
      renderForm();

      await choose(userEvent, "Item", "KZ 169 · Digital work equipment");

      expect(mocked.documentEdit).not.toHaveBeenCalled();
    });
  });

  describe("ANV estimate", () => {
    it("shows the amount, its formula and the tax year it counts in", () => {
      renderForm({ workShare: 60, estimate: estimate() });

      expect(screen.getByText("Counts in Tax year 2026")).toBeTruthy();
      expect(screen.getByText("€72.74")).toBeTruthy();
      expect(screen.getByText("€121.23 · 60 % for work")).toBeTruthy();
    });

    it("shows no formula when there is none", () => {
      renderForm({ estimate: estimate({ anv: "€99.00", formula: null }) });

      expect(screen.getByText("€99.00")).toBeTruthy();
      expect(screen.queryByText(/· \d+ % for work/)).toBeNull();
    });

    it("is absent until the amount paid is known", () => {
      renderForm({ estimate: null });

      expect(screen.queryByText(/Counts in/)).toBeNull();
      expect(screen.queryByRole("switch", { name: /Usual use/ })).toBeNull();
    });

    describe("GWG line", () => {
      const gwg = "€121.23 is below the GWG limit (€1,000.00): counts fully in 2026.";

      it("shows the text as a plain hint without an icon when the purchase is not spread", () => {
        renderForm({ estimate: estimate({ gwg }) });

        expect(screen.getByText(gwg).querySelector("svg")).toBeNull();
      });

      it("leaves the text out when the purchase is spread", () => {
        renderForm({ estimate: estimate({ gwg }), depreciation: depreciationView() });

        expect(screen.queryByText(gwg)).toBeNull();
      });
    });

    it("offers the usual use switch on, without the work share pop-up, while the share is the default", () => {
      renderForm({ workShare: 60, estimate: estimate() });

      expect(screen.getByRole<HTMLInputElement>("switch", { name: "Usual use (60 % for work)" }).checked).toBe(true);
      expect(screen.queryByRole("button", { name: "Work share" })).toBeNull();
    });

    it("saves a work share picked from the pop-up", async () => {
      renderForm({ workShare: 60, estimate: estimate({ defaultShare: 100 }) });

      await choose(userEvent, "Work share", "80 %");

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "workShare", value: "80" });
    });

    it("shows the field error of a refused work share", async () => {
      mocked.documentEdit.mockRejectedValue({ kind: "invalid_input", message: "x", code: null, field: { path: "document.workShare", message: "A share between 0 and 100 %" } });
      renderForm({ workShare: 60, estimate: estimate({ defaultShare: 100 }) });

      await choose(userEvent, "Work share", "80 %");

      expect((await screen.findByRole("alert")).textContent).toBe("A share between 0 and 100 %");
      expect(useStore.getState().toasts).toEqual([]);
    });
  });

  describe("depreciation", () => {
    it("is absent when the purchase is not spread", () => {
      renderForm();

      expect(screen.queryByRole("heading", { name: "Depreciation" })).toBeNull();
      expect(screen.queryByLabelText("Useful life")).toBeNull();
    });

    it("shows the block with its slices when the purchase is spread", () => {
      renderForm({ depreciation: depreciationView() });

      expect(screen.getByRole("heading", { name: "Depreciation" })).toBeTruthy();
      expect(within(screen.getByRole("list", { name: "Slices" })).getAllByRole("listitem")).toHaveLength(4);
    });

    it("shows the current useful life", () => {
      renderForm({ depreciation: depreciationView({ own: true, years: 5 }) });

      expect(popUpValue("Useful life")).toBe("5 years");
    });

    it("saves the chosen useful life", async () => {
      renderForm({ depreciation: depreciationView() });

      await choose(userEvent, "Useful life", "5 years");

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "usefulLife", years: 5 });
    });

    it("saves null when the rules' years are chosen after own years", async () => {
      renderForm({ depreciation: depreciationView({ own: true, years: 5 }) });

      await choose(userEvent, "Useful life", "As the rules say");

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "usefulLife", years: null });
    });

    it("saves nothing when the current useful life is chosen again", async () => {
      renderForm({ depreciation: depreciationView({ own: true, years: 5 }) });

      await choose(userEvent, "Useful life", "5 years");

      expect(mocked.documentEdit).not.toHaveBeenCalled();
    });

    it("shows a field error of the useful life", async () => {
      mocked.documentEdit.mockRejectedValue({ kind: "invalid_input", message: "x", code: null, field: { path: "document.usefulLife", message: "Useful life must be 1 to 15 years" } });
      renderForm({ depreciation: depreciationView() });

      await choose(userEvent, "Useful life", "5 years");

      expect((await screen.findByRole("alert")).textContent).toBe("Useful life must be 1 to 15 years");
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("is locked on a finished document", () => {
      renderForm({ state: "finished", depreciation: depreciationView() });

      expect(screen.getByRole("button", { name: "Useful life" })).toBeDisabled();
    });
  });

  describe("note", () => {
    it("saves a changed note when it loses focus", async () => {
      renderForm();

      await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Bought for the training");
      await userEvent.tab();

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "note", text: "Bought for the training" });
    });

    it("saves nothing when the note is left unchanged", async () => {
      renderForm({ note: "Bought for the training" });

      await userEvent.click(screen.getByRole("textbox", { name: "Note" }));
      await userEvent.tab();

      expect(mocked.documentEdit).not.toHaveBeenCalled();
    });
  });

  describe("invoice amount", () => {
    it("is hidden until More: invoice amount is opened, and hides again", async () => {
      renderForm();
      const toggle = screen.getByRole("button", { name: "More: invoice amount" });
      expect(toggle.getAttribute("aria-expanded")).toBe("false");
      expect(screen.queryByLabelText("Invoice amount")).toBeNull();

      await userEvent.click(toggle);
      expect(toggle.getAttribute("aria-expanded")).toBe("true");
      expect(screen.getByLabelText<HTMLInputElement>("Currency").value).toBe("EUR");

      await userEvent.click(toggle);
      expect(screen.queryByLabelText("Invoice amount")).toBeNull();
    });

    it("is open from the start when the document has one", () => {
      renderForm({ invoiceAmount: "129.00", invoiceCurrency: "USD" });

      expect(screen.getByLabelText<HTMLInputElement>("Invoice amount").value).toBe("129.00");
      expect(screen.getByLabelText<HTMLInputElement>("Currency").value).toBe("USD");
    });

    it("saves the typed amount with the current currency", async () => {
      renderForm();
      await userEvent.click(screen.getByRole("button", { name: "More: invoice amount" }));

      await userEvent.type(screen.getByLabelText("Invoice amount"), "129.00");
      await userEvent.tab();

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "invoice", amount: "129.00", currency: "EUR" });
    });

    it("saves a changed currency with the current amount", async () => {
      renderForm({ invoiceAmount: "129.00", invoiceCurrency: "EUR" });

      await typeInto("Currency", "USD");
      await userEvent.tab();

      expect(mocked.documentEdit).toHaveBeenCalledWith("doc-1", { field: "invoice", amount: "129.00", currency: "USD" });
    });
  });

  describe("invoice rate", () => {
    const rate = "1 USD = 0.9397 EUR (ECB, 10 Nov 2026)";

    it("shows the rate line below the invoice amount while the section is open", () => {
      renderForm({ invoiceAmount: "129.00", invoiceCurrency: "USD", invoiceRate: rate });

      expect(screen.getByText(rate)).toBeTruthy();
    });

    it("shows no line when Rust sends no rate", () => {
      renderForm({ invoiceAmount: "129.00", invoiceCurrency: "USD", invoiceRate: null });

      expect(screen.getByLabelText("Invoice amount")).toBeTruthy();
      expect(screen.queryByText(/ECB/)).toBeNull();
    });

    it("hides the line while the section is folded and shows it again when reopened", async () => {
      renderForm({ invoiceAmount: "129.00", invoiceCurrency: "USD", invoiceRate: rate });
      const toggle = screen.getByRole("button", { name: "More: invoice amount" });

      await userEvent.click(toggle);
      expect(screen.queryByText(rate)).toBeNull();

      await userEvent.click(toggle);
      expect(screen.getByText(rate)).toBeTruthy();
    });
  });

  describe("Exclude Document…", () => {
    it("asks to exclude when clicked", async () => {
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Exclude Document…" }));

      expect(onExclude).toHaveBeenCalled();
    });

    it("stays enabled for a finished document, whose fields are locked", async () => {
      renderForm({ state: "finished" });
      const link = screen.getByRole("button", { name: "Exclude Document…" });
      expect(link).toBeEnabled();
      expect(screen.getByLabelText("Vendor")).toBeDisabled();

      await userEvent.click(link);

      expect(onExclude).toHaveBeenCalled();
    });

    it("is absent for an excluded document", () => {
      renderForm({ state: "excluded" });

      expect(screen.queryByRole("button", { name: "Exclude Document…" })).toBeNull();
    });
  });

  describe("Replace PDF…", () => {
    it("replaces the PDF of the draft and says so with Undo", async () => {
      mocked.documentReplacePdf.mockResolvedValue("Replace PDF of Demo Cloud Ltd");
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Replace PDF…" }));

      await waitFor(() => expect(useStore.getState().toasts).toHaveLength(1));
      expect(mocked.documentReplacePdf).toHaveBeenCalledWith("doc-1");
      expect(useStore.getState().toasts[0]).toMatchObject({ kind: "success", message: "Replace PDF of Demo Cloud Ltd", action: { label: "Undo" } });
    });

    it("shows nothing when the file choice is cancelled", async () => {
      mocked.documentReplacePdf.mockResolvedValue(null);
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Replace PDF…" }));

      await waitFor(() => expect(mocked.documentReplacePdf).toHaveBeenCalled());
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("toasts the error when the PDF cannot be replaced", async () => {
      mocked.documentReplacePdf.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderForm();

      await userEvent.click(screen.getByRole("button", { name: "Replace PDF…" }));

      await waitFor(() => expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["error", "Disk full"]]));
    });

    it("is disabled with a hint on a finished document", async () => {
      renderForm({ state: "finished" });
      const button = screen.getByRole("button", { name: "Replace PDF…" });

      expect(button).toBeDisabled();
      expect(button.getAttribute("title")).toBe("Unlock the document to replace its PDF");
      await userEvent.click(button);
      expect(mocked.documentReplacePdf).not.toHaveBeenCalled();
    });

    it("is absent for an excluded document", () => {
      renderForm({ state: "excluded" });

      expect(screen.queryByRole("button", { name: "Replace PDF…" })).toBeNull();
    });
  });

  describe("a document that is not a draft", () => {
    it.each(["finished", "excluded"] as const)("disables every field when it is %s", (state) => {
      renderForm({ state });

      expect(screen.getByRole("group")).toBeDisabled();
      expect(screen.getByLabelText("Vendor")).toBeDisabled();
      expect(screen.getByLabelText("Item")).toBeDisabled();
      expect(screen.getByRole("button", { name: "Unlink Demo Cloud Ltd" })).toBeDisabled();
      expect(screen.getByRole("textbox", { name: "Note" })).toBeDisabled();
    });
  });
});

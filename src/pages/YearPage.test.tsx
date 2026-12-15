import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { installPageKeys, shownToasts } from "@burrow/ui";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type AttentionView, type KennzahlView } from "../api";
import { MenuHost } from "../components/MenuHost";
import { createQueryClient } from "../queries/queryClient";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { addPreview } from "../test/documents";
import { payslipsYear } from "../test/payslips";
import { renderWithQuery } from "../test/renderWithQuery";
import { settings } from "../test/settings";
import { attentionView, categoryChoice, kennzahlView, monthView, questionView, yearPage, yearRow } from "../test/year";
import { YearSheetHost } from "../year/YearSheetHost";
import { YearPage } from "./YearPage";

const mocked = vi.mocked(api, true);

/** The page as the shell shows it: the year and its chosen list are the route's. */
function Routed() {
  const route = useStore((s) => s.route);
  return route.page === "year" ? <YearPage year={route.year} attention={route.attention} view={route.view} /> : null;
}

const show = async (patch: Parameters<typeof yearPage>[0] = {}) => {
  mocked.yearPage.mockResolvedValue(yearPage(patch));
  useStore.setState({ route: { page: "year", year: 2026 } });
  renderWithQuery(
    <>
      <Routed />
      <MenuHost />
      <YearSheetHost />
    </>,
  );
  await screen.findByText("Draft · 1 invoice missing");
};

/** Like `show`, but keeps the query client, so `refresh` can bring newer data to the open page. */
const showWith = async (kennzahlen: KennzahlView[]): Promise<QueryClient> => {
  mocked.yearPage.mockResolvedValue(yearPage({ kennzahlen }));
  useStore.setState({ route: { page: "year", year: 2026 } });
  const client = createQueryClient();
  render(
    <QueryClientProvider client={client}>
      <Routed />
    </QueryClientProvider>,
  );
  await screen.findByText("Draft · 1 invoice missing");
  return client;
};

const refresh = (client: QueryClient, kennzahlen: KennzahlView[]) => {
  mocked.yearPage.mockResolvedValue(yearPage({ kennzahlen }));
  return act(async () => {
    await client.invalidateQueries();
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
};

const showView = (name: "Categories" | "Months" | "FinanzOnline") => userEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", addPreview: null, yearSheet: null });
  mocked.yearPage.mockRejectedValue({ kind: "not_found", message: "No tax year", code: null });
  mocked.documentAddChoose.mockResolvedValue(null);
  mocked.yearAnswer.mockResolvedValue(null);
  mocked.yearEvidenceChoose.mockResolvedValue(null);
  mocked.yearEntryAdd.mockResolvedValue("Add entry");
  mocked.yearEntryDelete.mockResolvedValue("Delete entry");
  mocked.yearEntryAttach.mockResolvedValue("Attach PDF");
  mocked.yearCloseCheck.mockResolvedValue({ blockers: [], warnings: [] });
  mocked.yearCategories.mockResolvedValue([]);
  mocked.yearOpenLink.mockResolvedValue(undefined);
  mocked.getSettings.mockResolvedValue(settings());
  mocked.updateSettings.mockResolvedValue(settings());
  mocked.payslipsYear.mockResolvedValue(payslipsYear());
  return installPageKeys();
});

describe("YearPage", () => {
  describe("hero", () => {
    it("shows the total and the progress", async () => {
      await show();

      expect(screen.getByText("€1,228.40")).toBeTruthy();
      expect(screen.getByText("Draft · 1 invoice missing")).toBeTruthy();
    });

    it.each(["Categories", "Months"] as const)("labels the total as work costs in the %s view", async (view) => {
      await show();

      await showView(view);

      expect(screen.getByText("Work costs 2026")).toBeTruthy();
      expect(screen.queryByText(/Total to enter in FinanzOnline/)).toBeNull();
    });

    it("labels the total with the year and ruleset in the FinanzOnline view", async () => {
      await show();

      await showView("FinanzOnline");

      expect(screen.getByText("Total to enter in FinanzOnline for 2026 · rules 2026 v1")).toBeTruthy();
      expect(screen.queryByText("Work costs 2026")).toBeNull();
    });

    describe("refund estimate", () => {
      const refundEstimate = { line: "Roughly €240 back", basis: "Based on a gross income of €40,000 (example)" };

      it("shows the estimate line with its basis as the tooltip", async () => {
        await show({ refundEstimate });

        expect(screen.getByText(refundEstimate.line).title).toBe(refundEstimate.basis);
      });

      it("shows no estimate when the page has none", async () => {
        await show({ refundEstimate: null });

        expect(screen.queryByText(/Roughly/)).toBeNull();
      });

      it.each(["Categories", "Months", "FinanzOnline"] as const)("shows the estimate in the %s view", async (view) => {
        await show({ refundEstimate });

        await showView(view);

        expect(screen.getByText(refundEstimate.line)).toBeTruthy();
      });
    });

    it("names the key of each view in its tooltip", async () => {
      await show();

      expect((["Categories", "Months", "FinanzOnline"] as const).map((name) => screen.getByRole("button", { name }).title)).toEqual(["Categories (⌥1)", "Months (⌥2)", "FinanzOnline (⌥3)"]);
    });

    it.each([
      ["{Alt>}2{/Alt}", "Work costs 2026", "Months"],
      ["{Alt>}3{/Alt}", "Total to enter in FinanzOnline for 2026 · rules 2026 v1", "FinanzOnline"],
    ] as const)("switches the view like a click on its segment when %s is pressed", async (keys, heading, view) => {
      await show();

      await userEvent.keyboard(keys);

      expect(screen.getByText(heading)).toBeTruthy();
      expect(screen.getByRole("button", { name: view }).getAttribute("aria-pressed")).toBe("true");
    });

    it("says there is no tax year when its page cannot be read", async () => {
      mocked.yearPage.mockRejectedValue({ kind: "not_found", message: "No tax year", code: null });
      renderWithQuery(<YearPage year={2026} />);

      expect(await screen.findByText("No tax year 2026")).toBeTruthy();
      expect(shownToasts()).toEqual([]);
    });

    it("asks for the page with the header filter as the query", async () => {
      useStore.setState({ filter: "books" });

      await show();

      expect(mocked.yearPage).toHaveBeenCalledWith(2026, "books");
    });
  });

  describe("questions", () => {
    it("shows each question with its help, unit and the answer prefilled", async () => {
      await show({ questions: [questionView({ value: "42", answered: true })] });

      const section = screen.getByRole("region", { name: "Your year" });
      expect(within(section).getByText("Count whole days")).toBeTruthy();
      expect(within(section).getByText("days")).toBeTruthy();
      expect(within(section).getByRole<HTMLInputElement>("textbox", { name: "Days worked from home" }).value).toBe("42");
    });

    it("hides the questions of a closed year", async () => {
      await show({ state: "closed", questions: [questionView()] });

      expect(screen.queryByRole("region", { name: "Your year" })).toBeNull();
    });

    it("saves the typed answer on blur", async () => {
      await show({ questions: [questionView()] });

      await userEvent.type(screen.getByRole("textbox", { name: "Days worked from home" }), "42");
      await userEvent.tab();

      expect(mocked.yearAnswer).toHaveBeenCalledWith(2026, "commute", "42");
    });

    it("saves the typed answer on Enter", async () => {
      await show({ questions: [questionView()] });

      await userEvent.type(screen.getByRole("textbox", { name: "Days worked from home" }), "17{Enter}");

      expect(mocked.yearAnswer).toHaveBeenCalledWith(2026, "commute", "17");
    });

    it("saves nothing when the answer is unchanged", async () => {
      await show({ questions: [questionView({ value: "42", answered: true })] });

      await userEvent.click(screen.getByRole("textbox", { name: "Days worked from home" }));
      await userEvent.tab();

      expect(mocked.yearAnswer).not.toHaveBeenCalled();
    });

    it("shows an answer that cannot be saved as a message under the field, keeping the typed text, without a toast", async () => {
      mocked.yearAnswer.mockRejectedValue({ kind: "invalid_input", message: "Enter a number", code: null });
      await show({ questions: [questionView()] });
      const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Days worked from home" });

      await userEvent.type(field, "x{Enter}");

      expect((await screen.findByRole("alert")).textContent).toBe("Enter a number");
      expect(field.value).toBe("x");
      expect(shownToasts()).toEqual([]);
    });
  });

  describe("questions filled from payslips", () => {
    const fromPayslips = () => questionView({ help: "Count whole days", source: "From your payslips · as of July", value: "122", answered: true });

    it("shows the source in place of the help", async () => {
      await show({ questions: [fromPayslips()] });

      const section = within(screen.getByRole("region", { name: "Your year" }));
      expect(section.getByText("From your payslips · as of July")).toBeTruthy();
      expect(section.queryByText("Count whole days")).toBeNull();
    });

    it("shows the value in a field that stays editable and saves a typed answer", async () => {
      await show({ questions: [fromPayslips()] });
      const input = screen.getByRole<HTMLInputElement>("textbox", { name: "Days worked from home" });
      expect(input.readOnly).toBe(false);
      expect(input.value).toBe("122");

      await userEvent.type(input, "5{Enter}");

      expect(mocked.yearAnswer).toHaveBeenCalledWith(2026, "commute", "1225");
    });
  });

  describe("payslip panel", () => {
    it("is hidden while the setting is off, and the page has no toggle of its own", async () => {
      await show();

      expect(screen.queryByRole("complementary", { name: "Your year by the payslips" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Show or hide payslips" })).toBeNull();
    });

    it("shows the year's payslips summary beside the page while the setting is on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ payslipPanel: true }));
      await show();

      expect(await screen.findByRole("complementary", { name: "Your year by the payslips" })).toBeTruthy();
      expect(mocked.payslipsYear).toHaveBeenCalledWith(2026);
    });
  });

  describe("needs attention", () => {
    it("shows no section when nothing needs attention", async () => {
      await show();

      expect(screen.queryByRole("region", { name: "Needs attention" })).toBeNull();
    });

    it.each([
      ["draft", "Open Draft"],
      ["undated", "Open"],
    ] as const)("opens the document of a %s entry with the year from its %s button", async (kind, name) => {
      await show({ attention: [attentionView({ kind, documentId: "doc-2" })] });

      await userEvent.click(within(screen.getByRole("region", { name: "Needs attention" })).getByRole("button", { name }));

      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-2", year: 2026 });
    });

    it("shows the title and detail of a changed-since-closing entry with no button in its row", async () => {
      await show({
        attention: [attentionView({ kind: "changed_since_closing", title: "Example Hosting", detail: "Amount changed since closing", documentId: null })],
      });

      const section = within(screen.getByRole("region", { name: "Needs attention" }));
      expect(section.getByText("Example Hosting")).toBeTruthy();
      expect(section.getByText("Amount changed since closing")).toBeTruthy();
      expect(section.queryByRole("button", { name: "Attach PDF…" })).toBeNull();
      expect(section.queryByRole("button", { name: /^Open/ })).toBeNull();
    });

    describe("with more than five entries", () => {
      const seven = () => Array.from({ length: 7 }, (_, i) => attentionView({ title: `Example Receipt ${i + 1}`, documentId: `doc-${i + 1}` }));

      it("shows the first five and a Show all link with the total", async () => {
        await show({ attention: seven() });

        const section = within(screen.getByRole("region", { name: "Needs attention" }));
        expect(section.getByText(/Example Receipt 5/)).toBeTruthy();
        expect(section.queryByText(/Example Receipt 6/)).toBeNull();
        expect(section.getByRole("button", { name: "Show all 7" })).toBeTruthy();
      });

      it("shows every entry after Show all, and the first five again after Show fewer", async () => {
        await show({ attention: seven() });

        await userEvent.click(screen.getByRole("button", { name: "Show all 7" }));
        expect(screen.getByText(/Example Receipt 7/)).toBeTruthy();

        await userEvent.click(screen.getByRole("button", { name: "Show fewer" }));
        expect(screen.queryByText(/Example Receipt 6/)).toBeNull();
        expect(screen.getByRole("button", { name: "Show all 7" })).toBeTruthy();
      });

      it("offers no link for exactly five entries", async () => {
        await show({ attention: seven().slice(0, 5) });

        expect(screen.getByText(/Example Receipt 5/)).toBeTruthy();
        expect(screen.queryByRole("button", { name: /Show all/ })).toBeNull();
      });
    });

    it("starts the add flow from a missing invoice's Attach PDF button", async () => {
      await show({ attention: [attentionView({ kind: "missing_invoice", title: "Example Hosting", detail: "No invoice yet", documentId: null })] });

      await userEvent.click(screen.getByRole("button", { name: "Attach PDF…" }));

      await vi.waitFor(() => expect(mocked.documentAddChoose).toHaveBeenCalledWith(null, null));
    });

    describe("a missing invoice that names its bank line", () => {
      const showLine = () => show({ attention: [attentionView({ kind: "missing_invoice", title: "Example Hosting", documentId: null, lineId: "line-9" })] });

      it("offers Assign in place of Attach PDF…", async () => {
        await showLine();

        expect(screen.getByRole("button", { name: "Assign Example Hosting" })).toBeTruthy();
        expect(screen.queryByRole("button", { name: "Attach PDF…" })).toBeNull();
      });

      it("starts the add flow on the bank line from the Assign menu", async () => {
        mocked.documentAddChoose.mockResolvedValue(addPreview());
        await showLine();

        await userEvent.click(screen.getByRole("button", { name: "Assign Example Hosting" }));
        await userEvent.click(await screen.findByRole("menuitem", { name: "Attach PDF…" }));

        await vi.waitFor(() => expect(mocked.documentAddChoose).toHaveBeenCalledWith("line-9", null));
      });
    });

    it("offers no Assign button for a missing invoice without a bank line", async () => {
      await show({ attention: [attentionView({ kind: "missing_invoice", title: "Example Hosting", documentId: null, lineId: null })] });

      expect(screen.queryByRole("button", { name: /^Assign / })).toBeNull();
    });

    it("keeps Open Draft for a draft that names a bank line", async () => {
      await show({ attention: [attentionView({ kind: "draft", documentId: "doc-2", lineId: "line-9" })] });

      expect(screen.getByRole("button", { name: "Open Draft" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: /^Assign / })).toBeNull();
    });

    describe("focused on one kind", () => {
      const mixed = () => [
        ...Array.from({ length: 6 }, (_, i) => attentionView({ kind: "missing_invoice", title: `Example Invoice ${i + 1}`, documentId: null })),
        attentionView({ kind: "draft", title: "Example Draft", documentId: "doc-2" }),
        attentionView({ kind: "undated", title: "Example Undated", documentId: "doc-3" }),
      ];
      const showFocused = async (attention: AttentionView[], kind: "missing_invoice" | "draft" | "undated" | "changed_since_closing") => {
        Element.prototype.scrollIntoView = vi.fn();
        mocked.yearPage.mockResolvedValue(yearPage({ attention }));
        renderWithQuery(<YearPage year={2026} attention={kind} />);
        await screen.findByText("Draft · 1 invoice missing");
      };

      it.each([
        ["missing_invoice", "Invoices to attach"],
        ["draft", "Drafts to finish"],
        ["undated", "Documents without a date"],
        ["changed_since_closing", "Changed since closing"],
      ] as const)("headlines the %s kind as %s", async (kind, heading) => {
        await showFocused(mixed(), kind);

        expect(screen.getByRole("heading", { name: new RegExp(`^${heading}`) })).toBeTruthy();
      });

      it("shows every item of that kind, past five, and none of the others", async () => {
        await showFocused(mixed(), "missing_invoice");

        const section = within(screen.getByRole("region", { name: "Needs attention" }));
        expect(section.getByText(/Example Invoice 6/)).toBeTruthy();
        expect(section.queryByText(/Example Draft/)).toBeNull();
        expect(section.queryByText(/Example Undated/)).toBeNull();
        expect(section.queryByRole("button", { name: /^Show all \d+$/ })).toBeNull();
      });

      it("shows every item again from the Show all link, which then disappears", async () => {
        await showFocused(mixed(), "draft");

        await userEvent.click(screen.getByRole("button", { name: "Show all 8 that need attention" }));

        const section = within(screen.getByRole("region", { name: "Needs attention" }));
        expect(section.getByText(/Example Draft/)).toBeTruthy();
        expect(section.getByText(/Example Undated/)).toBeTruthy();
        expect(section.getByRole("heading", { name: "Needs attention" })).toBeTruthy();
        expect(section.queryByRole("button", { name: /that need attention/ })).toBeNull();
      });

      it("offers no Show all link when every item is of that kind", async () => {
        await showFocused([attentionView({ kind: "draft", documentId: "doc-2" })], "draft");

        expect(screen.queryByRole("button", { name: /that need attention/ })).toBeNull();
      });
    });
  });

  describe("views", () => {
    const pressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed");

    it("starts an open year on Categories", async () => {
      await show();

      expect(pressed("Categories")).toBe("true");
      expect(pressed("Months")).toBe("false");
      expect(pressed("FinanzOnline")).toBe("false");
    });

    it("starts a closed year on FinanzOnline", async () => {
      await show({ state: "closed" });

      expect(pressed("FinanzOnline")).toBe("true");
      expect(pressed("Categories")).toBe("false");
      expect(screen.getByRole("region", { name: "KZ 720 Fachliteratur" })).toBeTruthy();
    });

    it("switches to the chosen view", async () => {
      await show();

      await showView("Months");

      expect(pressed("Months")).toBe("true");
    });

    it("offers Notes as the fourth view, which shows the year's notes editor", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "Ask about the home office rules", closed: false, archived: false });
      await show();

      await userEvent.click(screen.getByRole("button", { name: "Notes" }));

      expect(pressed("Notes")).toBe("true");
      expect(screen.getByRole("button", { name: "Notes" }).title).toBe("Notes (⌥4)");
      expect(await screen.findByRole("textbox", { name: "Notes on 2026" })).toBeTruthy();
      expect(await screen.findByText("Ask about the home office rules")).toBeTruthy();
    });

    it("names the chosen view in the route, with no Back step", async () => {
      useStore.setState({ back: [{ route: HOME, filter: "", scroll: 0 }] });
      await show();

      await showView("Months");

      expect(useStore.getState().route).toEqual({ page: "year", year: 2026, view: "months" });
      expect(useStore.getState().back).toHaveLength(1);
    });

    it("shows the chosen view again after Back from a document opened from the year", async () => {
      await show();
      await showView("FinanzOnline");
      act(() => useStore.getState().navigate({ page: "document", documentId: "doc-1", year: 2026 }));
      expect(screen.queryByRole("button", { name: "Months" })).toBeNull();

      act(() => useStore.getState().goBack());

      expect((await screen.findByRole("button", { name: "FinanzOnline" })).getAttribute("aria-pressed")).toBe("true");
      expect(pressed("Categories")).toBe("false");
    });

    it("names the key of each view in its tooltip", async () => {
      await show();

      const titles = ["Categories", "Months", "FinanzOnline"].map((name) => screen.getByRole("button", { name }).title);
      expect(titles).toEqual(["Categories (⌥1)", "Months (⌥2)", "FinanzOnline (⌥3)"]);
    });
  });

  describe("stepping between tax years by key", () => {
    const taxYears = [2027, 2026, 2025].map((year) => ({ year, state: "open" as const, ruleset: `${year} v1` }));

    const pressUntilNavigated = (key: string) =>
      vi.waitFor(async () => {
        await userEvent.keyboard(key);
        expect(useStore.getState().route.page).toBe("year");
      });

    it.each([
      ["←", "{ArrowLeft}", 2025],
      ["H", "h", 2025],
      ["P", "p", 2025],
      ["→", "{ArrowRight}", 2027],
      ["L", "l", 2027],
      ["N", "n", 2027],
    ])("opens the neighbouring tax year on %s", async (_name, key, year) => {
      mocked.listTaxYears.mockResolvedValue(taxYears);
      await show();

      await pressUntilNavigated(key);

      expect(useStore.getState().route).toEqual({ page: "year", year });
    });

    it("stays on the newest tax year on →", async () => {
      mocked.listTaxYears.mockResolvedValue(taxYears.filter((y) => y.year <= 2026));
      await show();
      await vi.waitFor(() => expect(mocked.listTaxYears).toHaveBeenCalled());
      await vi.waitFor(async () => {
        await userEvent.keyboard("{ArrowLeft}");
        expect(useStore.getState().route).toEqual({ page: "year", year: 2025 });
      });
      useStore.setState({ route: { page: "year", year: 2026 } });

      await userEvent.keyboard("{ArrowRight}");

      expect(useStore.getState().route).toEqual({ page: "year", year: 2026 });
    });
  });

  describe("Categories", () => {
    it("lists each category by its plain label with its examples and total, and no Kennzahl", async () => {
      await show();

      const category = within(screen.getByRole("region", { name: "Work books" }));
      expect(category.getByText("Books, journals")).toBeTruthy();
      expect(category.getByText("€1,000.00")).toBeTruthy();
      expect(screen.queryByText(/KZ 720/)).toBeNull();
      expect(screen.queryByText("Fachliteratur")).toBeNull();
      expect(screen.queryByRole("button", { name: /^Copy / })).toBeNull();
    });

    it("lists a category without entries with its examples, no total and its add button", async () => {
      await show({ kennzahlen: [kennzahlView({ rows: [], total: "€0.00", add: "amount" })] });

      const category = within(screen.getByRole("region", { name: "Work books" }));
      expect(category.getByText("Books, journals")).toBeTruthy();
      expect(category.queryByText("€0.00")).toBeNull();
      expect(category.getByRole("button", { name: "+ Amount" })).toBeTruthy();
    });

    describe("the total slot in the category head", () => {
      const totalSlot = () => screen.getByRole("region", { name: "Work books" }).querySelector(".category__total") as HTMLElement;
      const head = () => totalSlot().parentElement as HTMLElement;

      it("follows the add button and is empty while the category has no entries", async () => {
        await show({ kennzahlen: [kennzahlView({ rows: [], total: "€0.00", add: "amount" })] });

        expect(totalSlot().textContent).toBe("");
        expect(totalSlot().previousElementSibling).toBe(screen.getByRole("button", { name: "+ Amount" }));
      });

      it("shows the total after the add button once the category has entries", async () => {
        await show({ kennzahlen: [kennzahlView({ add: "amount" })] });

        expect(totalSlot().textContent).toBe("€1,000.00");
        expect(totalSlot().previousElementSibling).toBe(screen.getByRole("button", { name: "+ Amount" }));
      });

      it("fills the same slot when the first entry arrives, without adding an element to the head", async () => {
        const client = await showWith([kennzahlView({ rows: [], total: "€0.00", add: "amount" })]);
        const slot = totalSlot();
        const parts = head().children.length;

        await refresh(client, [kennzahlView({ add: "amount" })]);

        expect(totalSlot()).toBe(slot);
        expect(slot.textContent).toBe("€1,000.00");
        expect(head().children.length).toBe(parts);
      });

      it("keeps the slot in a closed year, where there is no add button", async () => {
        await show({ state: "closed", kennzahlen: [kennzahlView()] });
        await showView("Categories");

        expect(totalSlot().textContent).toBe("€1,000.00");
      });
    });

    it("shows no examples hint for a category that has none", async () => {
      await show({ kennzahlen: [kennzahlView({ examples: null })] });

      expect(within(screen.getByRole("region", { name: "Work books" })).queryByText("Books, journals")).toBeNull();
    });

    it("shows neither the item's hint nor its note", async () => {
      await show({ kennzahlen: [kennzahlView({ hint: "Only the work share counts", note: "Estimated from 3 documents" })] });

      expect(screen.queryByText("Estimated from 3 documents")).toBeNull();
      expect(screen.queryByText("Only the work share counts")).toBeNull();
    });

    describe("an item's link", () => {
      const withLink = () => kennzahlView({ key: "commute", link: "BMF Pendlerrechner" });

      it("shows the link under the examples as a button", async () => {
        await show({ kennzahlen: [withLink()] });

        const category = within(screen.getByRole("region", { name: "Work books" }));
        const examples = category.getByText("Books, journals");
        const link = category.getByRole("button", { name: "BMF Pendlerrechner" });
        expect(examples.compareDocumentPosition(link) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      });

      it("opens the item's link for the year when clicked", async () => {
        await show({ kennzahlen: [withLink()] });

        await userEvent.click(screen.getByRole("button", { name: "BMF Pendlerrechner" }));

        expect(mocked.yearOpenLink).toHaveBeenCalledWith(2026, "commute");
      });

      it("reports a link that cannot be opened as an error toast", async () => {
        mocked.yearOpenLink.mockRejectedValue({ kind: "io", message: "Cannot open the browser", code: null });
        await show({ kennzahlen: [withLink()] });

        await userEvent.click(screen.getByRole("button", { name: "BMF Pendlerrechner" }));

        await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Cannot open the browser"]));
      });

      it("shows no link button for an item without a link", async () => {
        await show();

        expect(screen.queryByRole("button", { name: /Pendlerrechner/ })).toBeNull();
      });
    });

    it("keeps the data's order", async () => {
      await show({
        kennzahlen: [
          kennzahlView({ key: "b", kz: "724", label: "Other costs" }),
          kennzahlView({ key: "a", kz: "720", label: "Work books" }),
        ],
      });

      expect(screen.getAllByRole("region", { name: /^(Other costs|Work books)$/ }).map((r) => r.getAttribute("aria-label"))).toEqual(["Other costs", "Work books"]);
    });
  });

  describe("hidden categories", () => {
    const union = () => kennzahlView({ key: "union", kz: "300", name: "Gewerkschaftsbeiträge", label: "Union dues", examples: null, rows: [], total: "€0.00", hidden: true });
    const hiddenNote = (text: RegExp) => screen.queryByText(text);

    it("leaves out a hidden category without entries and says how many are hidden", async () => {
      await show({ kennzahlen: [kennzahlView(), union()] });

      expect(screen.getByRole("region", { name: "Work books" })).toBeTruthy();
      expect(screen.queryByRole("region", { name: "Union dues" })).toBeNull();
      expect(hiddenNote(/1 hidden category/)).toBeTruthy();
      expect(screen.getByRole("button", { name: "Show" })).toBeTruthy();
    });

    it("counts several hidden categories in the plural", async () => {
      await show({ kennzahlen: [kennzahlView(), union(), { ...union(), key: "other", label: "Other costs" }] });

      expect(hiddenNote(/2 hidden categories/)).toBeTruthy();
    });

    it("lists the hidden categories after Show and hides them again after Hide again", async () => {
      await show({ kennzahlen: [kennzahlView(), union()] });

      await userEvent.click(screen.getByRole("button", { name: "Show" }));
      expect(screen.getByRole("region", { name: "Union dues" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Show" })).toBeNull();

      await userEvent.click(screen.getByRole("button", { name: "Hide again" }));
      expect(screen.queryByRole("region", { name: "Union dues" })).toBeNull();
      expect(screen.getByRole("button", { name: "Show" })).toBeTruthy();
    });

    const follows = (earlier: Element, later: Element) => Boolean(earlier.compareDocumentPosition(later) & Node.DOCUMENT_POSITION_FOLLOWING);
    const regionNames = () => screen.getAllByRole("region", { name: /^(Work books|Other costs|Union dues)$/ }).map((r) => r.getAttribute("aria-label"));

    it("lists the revealed categories below the hidden line, after the shown ones", async () => {
      await show({ kennzahlen: [union(), kennzahlView()] });

      await userEvent.click(screen.getByRole("button", { name: "Show" }));

      const line = screen.getByText(/1 hidden category/);
      expect(follows(screen.getByRole("region", { name: "Work books" }), line)).toBe(true);
      expect(follows(line, screen.getByRole("region", { name: "Union dues" }))).toBe(true);
    });

    it("keeps the order of the shown categories the same before and after Show", async () => {
      await show({ kennzahlen: [kennzahlView({ key: "b", kz: "724", label: "Other costs" }), union(), kennzahlView({ key: "a", kz: "720", label: "Work books" })] });
      const before = regionNames();

      await userEvent.click(screen.getByRole("button", { name: "Show" }));

      expect(before).toEqual(["Other costs", "Work books"]);
      expect(regionNames()).toEqual(["Other costs", "Work books", "Union dues"]);
    });

    it("keeps the hidden line while the categories are revealed", async () => {
      await show({ kennzahlen: [kennzahlView(), union()] });

      await userEvent.click(screen.getByRole("button", { name: "Show" }));

      expect(screen.getByText(/1 hidden category/)).toBeTruthy();
      expect(screen.getByRole("button", { name: "Hide again" })).toBeTruthy();
    });

    it("keeps a category that is not hidden above the hidden line when another one is revealed", async () => {
      await show({ kennzahlen: [kennzahlView({ key: "b", kz: "724", label: "Other costs" }), union(), kennzahlView()] });

      await userEvent.click(screen.getByRole("button", { name: "Show" }));

      const line = screen.getByText(/1 hidden category/);
      expect(follows(screen.getByRole("region", { name: "Other costs" }), line)).toBe(true);
      expect(follows(line, screen.getByRole("region", { name: "Union dues" }))).toBe(true);
    });

    it("shows no hidden note when no category is hidden", async () => {
      await show({ kennzahlen: [kennzahlView({ rows: [] })] });

      expect(screen.getByRole("region", { name: "Work books" })).toBeTruthy();
      expect(hiddenNote(/hidden/)).toBeNull();
      expect(screen.queryByRole("button", { name: "Show" })).toBeNull();
    });

    describe("while the page is open", () => {
      const withEntry = () => ({ ...union(), rows: [yearRow({ id: "e9", kind: "amount", title: "Example Union fee" })], total: "€60.00", hidden: false });

      it("keeps a revealed category in the hidden list when it gets its first entry", async () => {
        const client = await showWith([kennzahlView(), union()]);
        await userEvent.click(screen.getByRole("button", { name: "Show" }));

        await refresh(client, [kennzahlView(), withEntry()]);

        expect(regionNames()).toEqual(["Work books", "Union dues"]);
        const line = screen.getByText(/1 hidden category/);
        expect(follows(line, screen.getByRole("region", { name: "Union dues" }))).toBe(true);
        expect(within(screen.getByRole("region", { name: "Union dues" })).getByText("€60.00")).toBeTruthy();
      });

      it("keeps counting a category as hidden after it gets an entry while it is folded", async () => {
        const client = await showWith([kennzahlView(), union()]);

        await refresh(client, [kennzahlView(), withEntry()]);

        expect(screen.queryByRole("region", { name: "Union dues" })).toBeNull();
        expect(hiddenNote(/1 hidden category/)).toBeTruthy();
      });

      it("keeps a category in the main list when its last entry is deleted", async () => {
        const client = await showWith([kennzahlView()]);

        await refresh(client, [kennzahlView({ rows: [], hidden: true })]);

        expect(screen.getByRole("region", { name: "Work books" })).toBeTruthy();
        expect(hiddenNote(/hidden/)).toBeNull();
        expect(screen.queryByRole("button", { name: "Show" })).toBeNull();
      });

      it("applies a changed choice of shown categories at once", async () => {
        const client = await showWith([kennzahlView(), union()]);

        await refresh(client, [kennzahlView(), { ...union(), hidden: false }]);

        expect(screen.getByRole("region", { name: "Union dues" })).toBeTruthy();
        expect(hiddenNote(/hidden/)).toBeNull();
      });

      it("folds a category away at once when the choice turns it off while it stays empty", async () => {
        const client = await showWith([kennzahlView(), { ...union(), hidden: false }]);
        expect(screen.getByRole("region", { name: "Union dues" })).toBeTruthy();

        await refresh(client, [kennzahlView(), union()]);

        expect(screen.queryByRole("region", { name: "Union dues" })).toBeNull();
        expect(hiddenNote(/1 hidden category/)).toBeTruthy();
      });

      it("keeps a category in the main list when it gets an entry and Rust stops calling it hidden", async () => {
        const client = await showWith([kennzahlView(), { ...union(), hidden: false }]);

        await refresh(client, [kennzahlView(), withEntry()]);

        expect(screen.getByRole("region", { name: "Union dues" })).toBeTruthy();
        expect(hiddenNote(/hidden/)).toBeNull();
      });

      it("sorts the categories again by what Rust calls hidden when the search changes", async () => {
        const client = await showWith([kennzahlView(), union()]);
        await userEvent.click(screen.getByRole("button", { name: "Show" }));
        await refresh(client, [kennzahlView(), withEntry()]);
        mocked.yearPage.mockResolvedValue(yearPage({ kennzahlen: [kennzahlView(), withEntry()] }));

        act(() => useStore.setState({ filter: "union" }));

        await vi.waitFor(() => expect(hiddenNote(/hidden/)).toBeNull());
        expect(screen.getByRole("region", { name: "Union dues" })).toBeTruthy();
      });

      it("sorts the categories again by what Rust calls hidden when another year opens", async () => {
        await showWith([kennzahlView(), union()]);
        mocked.yearPage.mockResolvedValue(yearPage({ year: 2025, kennzahlen: [kennzahlView(), { ...union(), hidden: false }] }));

        act(() => useStore.getState().navigate({ page: "year", year: 2025 }));

        expect(await screen.findByRole("region", { name: "Union dues" })).toBeTruthy();
        expect(hiddenNote(/hidden/)).toBeNull();
      });
    });
  });

  describe("FinanzOnline", () => {
    const pauschale = "Below the Werbungskostenpauschale of €132";
    const names = () => screen.getAllByRole("region", { name: /^KZ / }).map((r) => r.getAttribute("aria-label"));
    const oneGroup = (keys: string[]) => [{ step: 3, title: "Werbungskosten", groups: [{ title: "Allgemein", note: null, keys }] }];

    it("lists exactly the Kennzahlen the filing names, in the filing order, with KZ and legal name", async () => {
      await show({
        state: "closed",
        filing: oneGroup(["equipment", "books", "other"]),
        kennzahlen: [
          kennzahlView({ key: "other", kz: "724", name: "Sonstige Werbungskosten" }),
          kennzahlView({ key: "unlisted", kz: "300", name: "Nicht aufgeführt" }),
          kennzahlView({ key: "books", kz: "720", name: "Fachliteratur" }),
          kennzahlView({ key: "equipment", kz: "169", name: "Arbeitsmittel" }),
        ],
      });

      expect(names()).toEqual(["KZ 169 Arbeitsmittel", "KZ 720 Fachliteratur", "KZ 724 Sonstige Werbungskosten"]);
      expect(screen.getByText("KZ 720")).toBeTruthy();
    });

    it("says nothing is to be entered and lists no Kennzahl when the filing is empty", async () => {
      await show({ state: "closed", filing: [], kennzahlen: [kennzahlView({ key: "empty", kz: "300", name: "Leere Position", copy: "0,00", rows: [] })] });

      expect(screen.getByText("Nothing to enter for 2026 yet; fields without an amount stay empty in FinanzOnline.")).toBeTruthy();
      expect(screen.queryAllByRole("region", { name: /^KZ / })).toEqual([]);
    });

    it("does not say nothing is to be entered when the filing has Kennzahlen", async () => {
      await show({ state: "closed", filing: oneGroup(["a"]), kennzahlen: [kennzahlView({ key: "a", kz: "720", name: "Fachliteratur" })] });

      expect(screen.getByRole("region", { name: "KZ 720 Fachliteratur" })).toBeTruthy();
      expect(screen.queryByText(/Nothing to enter for/)).toBeNull();
    });

    it("lists a hidden Kennzahl the filing names", async () => {
      await show({ state: "closed", kennzahlen: [kennzahlView({ key: "union", kz: "300", name: "Gewerkschaftsbeiträge", hidden: true })] });

      expect(names()).toEqual(["KZ 300 Gewerkschaftsbeiträge"]);
    });

    it("follows the filing order even where it disagrees with the Kennzahl numbers", async () => {
      await show({
        state: "closed",
        filing: oneGroup(["a", "b"]),
        kennzahlen: [kennzahlView({ key: "b", kz: "169", name: "Hundert" }), kennzahlView({ key: "a", kz: "1000", name: "Tausend" })],
      });

      expect(names()).toEqual(["KZ 1000 Tausend", "KZ 169 Hundert"]);
    });

    it("leaves out an item the form does not name", async () => {
      await show({
        state: "closed",
        filing: oneGroup(["a"]),
        kennzahlen: [kennzahlView({ key: "a", kz: "720", name: "Fachliteratur" }), kennzahlView({ key: "b", kz: "169", name: "Hundert" })],
      });

      expect(names()).toEqual(["KZ 720 Fachliteratur"]);
    });

    describe("the L1 form's tabs and groups", () => {
      const items = [kennzahlView({ key: "a", kz: "169", name: "Hundert" }), kennzahlView({ key: "b", kz: "720", name: "Fachliteratur" }), kennzahlView({ key: "c", kz: "724", name: "Sonstige" })];

      it("shows the tab's step and title as a heading", async () => {
        await show({ state: "closed", filing: [{ step: 3, title: "Pendlerpauschale/-euro, Werbungskosten", groups: [{ title: "Allgemein", note: null, keys: ["a"] }] }], kennzahlen: items });

        const heading = screen.getByRole("heading", { level: 3 });
        expect(heading.textContent).toBe("Tab 3Pendlerpauschale/-euro, Werbungskosten");
      });

      it("shows no Tab label for a tab without a step", async () => {
        await show({ state: "closed", filing: [{ step: null, title: "Sonstiges", groups: [{ title: "Allgemein", note: null, keys: ["a"] }] }], kennzahlen: items });

        expect(screen.getByRole("heading", { level: 3 }).textContent).toBe("Sonstiges");
        expect(screen.queryByText(/^Tab /)).toBeNull();
      });

      it("lists each group's Kennzahlen under its heading in the group's order, not the number order", async () => {
        await show({
          state: "closed",
          filing: [
            {
              step: 3,
              title: "Werbungskosten",
              groups: [
                { title: "Erste Gruppe", note: null, keys: ["c", "a"] },
                { title: "Zweite Gruppe", note: null, keys: ["b"] },
              ],
            },
          ],
          kennzahlen: items,
        });

        const regions = (group: string) => within(screen.getByRole("region", { name: group })).getAllByRole("region", { name: /^KZ / }).map((r) => r.getAttribute("aria-label"));
        expect(screen.getAllByRole("heading", { level: 4 }).map((h) => h.textContent)).toEqual(["Erste Gruppe", "Zweite Gruppe"]);
        expect(regions("Erste Gruppe")).toEqual(["KZ 724 Sonstige", "KZ 169 Hundert"]);
        expect(regions("Zweite Gruppe")).toEqual(["KZ 720 Fachliteratur"]);
      });

      it("shows a group's note inside the group", async () => {
        await show({ state: "closed", filing: [{ step: 3, title: "Werbungskosten", groups: [{ title: "Allgemein", note: "Nur bei Fahrten über 20 km", keys: ["a"] }] }], kennzahlen: items });

        expect(within(screen.getByRole("region", { name: "Allgemein" })).getByText("Nur bei Fahrten über 20 km")).toBeTruthy();
      });

      it("shows a group without a title with no group heading but with its Kennzahlen", async () => {
        await show({ state: "closed", filing: [{ step: 3, title: "Werbungskosten", groups: [{ title: "", note: null, keys: ["a", "b"] }] }], kennzahlen: items });

        expect(screen.queryByRole("heading", { level: 4 })).toBeNull();
        expect(names()).toEqual(["KZ 169 Hundert", "KZ 720 Fachliteratur"]);
      });
    });

    it("shows the legal name and no plain label or examples", async () => {
      await show({ state: "closed" });

      expect(screen.getByText("Fachliteratur")).toBeTruthy();
      expect(screen.queryByText("Work books")).toBeNull();
      expect(screen.queryByText("Books, journals")).toBeNull();
    });

    it("shows an item's note", async () => {
      await show({ state: "closed", kennzahlen: [kennzahlView({ note: "About €928.40 counts" })] });

      expect(screen.getByText("About €928.40 counts")).toBeTruthy();
    });

    it("shows an item's hint above its note", async () => {
      await show({ state: "closed", kennzahlen: [kennzahlView({ hint: "Only the work share counts", note: "About €928.40 counts" })] });

      const hint = screen.getByText("Only the work share counts");
      const note = screen.getByText("About €928.40 counts");
      expect(hint.compareDocumentPosition(note) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    describe("an item's link", () => {
      const withLink = () => kennzahlView({ key: "commute", hint: "Only the work share counts", link: "BMF Pendlerrechner" });

      it("shows the link under the hint as a button", async () => {
        await show({ state: "closed", kennzahlen: [withLink()] });

        const hint = screen.getByText("Only the work share counts");
        const link = screen.getByRole("button", { name: "BMF Pendlerrechner" });
        expect(hint.compareDocumentPosition(link) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      });

      it("opens the item's link for the year when clicked", async () => {
        await show({ state: "closed", kennzahlen: [withLink()] });

        await userEvent.click(screen.getByRole("button", { name: "BMF Pendlerrechner" }));

        expect(mocked.yearOpenLink).toHaveBeenCalledWith(2026, "commute");
      });

      it("reports a link that cannot be opened as an error toast", async () => {
        mocked.yearOpenLink.mockRejectedValue({ kind: "io", message: "Cannot open the browser", code: null });
        await show({ state: "closed", kennzahlen: [withLink()] });

        await userEvent.click(screen.getByRole("button", { name: "BMF Pendlerrechner" }));

        await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Cannot open the browser"]));
      });

      it("shows no link button for an item without a link", async () => {
        await show({ state: "closed" });

        expect(screen.queryByRole("button", { name: /Pendlerrechner/ })).toBeNull();
      });
    });

    it("shows Not counted instead of a copy button for a reported item", async () => {
      await show({ state: "closed", kennzahlen: [kennzahlView({ reported: true })] });

      expect(screen.getByText("Not counted")).toBeTruthy();
      expect(screen.queryByRole("button", { name: /^Copy / })).toBeNull();
    });

    it("is reachable in an open year with the same list and order", async () => {
      await show({ filing: oneGroup(["a", "b"]), kennzahlen: [kennzahlView({ key: "b", kz: "724", name: "Sonstige" }), kennzahlView({ key: "a", kz: "720", name: "Fachliteratur", rows: [] })] });

      await showView("FinanzOnline");

      expect(names()).toEqual(["KZ 720 Fachliteratur", "KZ 724 Sonstige"]);
    });

    it("puts the Pauschale note above the items and shows it in no other view", async () => {
      await show({ state: "closed", pauschaleNote: pauschale });

      const note = screen.getByText(pauschale);
      const firstItem = screen.getByRole("region", { name: "KZ 720 Fachliteratur" });
      expect(note.compareDocumentPosition(firstItem) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

      await showView("Categories");
      expect(screen.queryByText(pauschale)).toBeNull();
      await showView("Months");
      expect(screen.queryByText(pauschale)).toBeNull();
    });

    it("shows no Pauschale note when the year has none", async () => {
      await show({ state: "closed" });

      expect(screen.queryByText(/Pauschale/)).toBeNull();
    });

    it("copies a Kennzahl's plain number and says so", async () => {
      await show({ state: "closed" });

      await userEvent.click(screen.getByRole("button", { name: "Copy 1228,40 for KZ 720" }));

      expect(navigator.clipboard.writeText).toHaveBeenCalledWith("1228,40");
      await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Copied 1228,40 for KZ 720"]));
    });

    it("shows the total on the copy button while the clipboard gets the plain number", async () => {
      await show({ state: "closed", kennzahlen: [kennzahlView({ copy: "4536,00", total: "€4,536.00" })] });

      const button = screen.getByRole("button", { name: "Copy 4536,00 for KZ 720" });
      expect(button.textContent).toBe("€4,536.00");
      await userEvent.click(button);

      expect(navigator.clipboard.writeText).toHaveBeenCalledWith("4536,00");
      await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Copied 4536,00 for KZ 720"]));
    });

    it("reports a failed copy as an error toast", async () => {
      vi.mocked(navigator.clipboard.writeText).mockRejectedValueOnce({ kind: "io", message: "Clipboard unavailable", code: null });
      await show({ state: "closed" });

      await userEvent.click(screen.getByRole("button", { name: "Copy 1228,40 for KZ 720" }));

      await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Couldn't copy"]));
    });

    it("offers neither Delete, Attach PDF nor an add button on its rows", async () => {
      await show({ kennzahlen: [kennzahlView({ add: "amount", rows: [yearRow({ id: "e1", kind: "amount", title: "Example Desk Lamp", attach: true })] })] });

      await showView("FinanzOnline");

      expect(screen.queryByRole("button", { name: /^Delete / })).toBeNull();
      expect(screen.queryByRole("button", { name: "Attach PDF…" })).toBeNull();
      expect(screen.queryByRole("button", { name: /^\+ / })).toBeNull();
    });
  });

  describe("rows", () => {

    it("shows a row's title, Draft pill and detail", async () => {
      await show({ kennzahlen: [kennzahlView({ rows: [yearRow({ draft: true })] })] });

      const row = screen.getByRole("button", { name: /Demo Books Ltd/ });
      expect(within(row).getByText("Draft")).toBeTruthy();
      expect(within(row).getByText("10 Nov · 60 % of €22.48")).toBeTruthy();
    });

    it("names the year a row is carried from", async () => {
      await show({ kennzahlen: [kennzahlView({ rows: [yearRow({ carriedFrom: 2025 })] })] });

      expect(within(screen.getByRole("button", { name: /Demo Books Ltd/ })).getByText("From 2025")).toBeTruthy();
    });

    it("shows no From pill on a row that is not carried", async () => {
      await show();

      expect(within(screen.getByRole("button", { name: /Demo Books Ltd/ })).queryByText(/^From /)).toBeNull();
    });

    it("shows row amounts only when a Kennzahl has several rows", async () => {
      await show({
        kennzahlen: [
          kennzahlView({ rows: [yearRow({ id: "d1", title: "Demo Books Ltd", amount: "€13.49" })] }),
          kennzahlView({ key: "169", kz: "169", name: "Digital work equipment", label: "Work equipment", copy: "100,00", rows:[yearRow({ id: "d2", title: "Sample Laptop", amount: "€60.00" }), yearRow({ id: "d3", title: "Sample Monitor", amount: "€40.00" })] }),
        ],
      });

      expect(within(screen.getByRole("region", { name: "Work books" })).queryByText("€13.49")).toBeNull();
      const multi = within(screen.getByRole("region", { name: "Work equipment" }));
      expect(multi.getByText("€60.00")).toBeTruthy();
      expect(multi.getByText("€40.00")).toBeTruthy();
    });

    it("opens the document of a document row with the year", async () => {
      await show();

      await userEvent.click(screen.getByRole("button", { name: /Demo Books Ltd/ }));

      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-1", year: 2026 });
    });

    it("keeps a bank line row from being opened", async () => {
      await show({ kennzahlen: [kennzahlView({ rows: [yearRow({ id: "line-1", kind: "line", title: "Example Union dues" })] })] });

      expect(screen.getByRole<HTMLButtonElement>("button", { name: /Example Union dues/ }).disabled).toBe(true);
    });
  });

  describe("adding to a Kennzahl", () => {
    const amountRow = (patch: Parameters<typeof yearRow>[0] = {}) => yearRow({ id: "e1", kind: "amount", title: "Example Desk Lamp", ...patch });
    const tripRow = () => yearRow({ id: "t1", kind: "trip", title: "Linz · client workshop" });
    const toastMessages = () => shownToasts().map((t) => t.message);
    const group = (name: string) => within(screen.getByRole("group", { name }));

    beforeEach(() => {
      mocked.documentAddChoose.mockResolvedValue(null);
      mocked.yearEvidenceChoose.mockResolvedValue(null);
      mocked.yearEntryAdd.mockResolvedValue("Add entry");
      mocked.yearEntryDelete.mockResolvedValue("Delete entry");
    });

    describe("buttons in the Kennzahl head", () => {
      it.each([
        ["document", "+ Document"],
        ["amount", "+ Amount"],
        ["trip", "+ Trip"],
      ] as const)("shows %s as %s in an open year", async (add, name) => {
        await show({ kennzahlen: [kennzahlView({ add })] });

        expect(screen.getByRole("button", { name })).toBeTruthy();
      });

      it("shows no add button when the Kennzahl takes nothing to add", async () => {
        await show();

        expect(screen.queryByRole("button", { name: /^\+ / })).toBeNull();
      });

      it("shows no add button in a closed year", async () => {
        await show({ state: "closed", kennzahlen: [kennzahlView({ add: "amount" })] });
        await showView("Categories");

        expect(screen.queryByRole("button", { name: /^\+ / })).toBeNull();
      });

      it("shows no add button for a reported item", async () => {
        await show({ kennzahlen: [kennzahlView({ add: "amount", reported: true })] });

        expect(screen.queryByRole("button", { name: /^\+ / })).toBeNull();
      });
    });

    describe("document", () => {
      it("opens the add sheet with the Kennzahl's item preset", async () => {
        const preview = addPreview({ itemKey: "720" });
        mocked.documentAddChoose.mockResolvedValue(preview);
        await show({ kennzahlen: [kennzahlView({ key: "720", add: "document" })] });

        await userEvent.click(screen.getByRole("button", { name: "+ Document" }));

        await vi.waitFor(() => expect(useStore.getState().addPreview).toEqual(preview));
        expect(mocked.documentAddChoose).toHaveBeenCalledWith(null, "720");
      });

      it("opens nothing when no PDF is chosen", async () => {
        await show({ kennzahlen: [kennzahlView({ add: "document" })] });

        await userEvent.click(screen.getByRole("button", { name: "+ Document" }));

        await vi.waitFor(() => expect(mocked.documentAddChoose).toHaveBeenCalled());
        expect(useStore.getState().addPreview).toBeNull();
      });
    });

    describe("trip", () => {
      const showTrip = () => show({ kennzahlen: [kennzahlView({ key: "trips", kz: "721", name: "Trips", label: "Business trips", add: "trip", rate: "€0.50 per km" })] });
      const openTrip = async () => {
        await showTrip();
        await userEvent.click(screen.getByRole("button", { name: "+ Trip" }));
      };
      const fillTrip = async () => {
        const fields = group("Add a trip to Business trips");
        const date = fields.getByLabelText("Date");
        await userEvent.clear(date);
        await userEvent.type(date, "2026-11-05");
        await userEvent.type(fields.getByRole("textbox", { name: "Destination and purpose" }), "Linz · client workshop");
        await userEvent.type(fields.getByRole("textbox", { name: "Kilometres" }), "312");
      };

      it("opens an inline group with date, destination, kilometres and the rate", async () => {
        await openTrip();

        const fields = group("Add a trip to Business trips");
        expect(fields.getByLabelText("Date")).toBeTruthy();
        expect(fields.getByRole("textbox", { name: "Destination and purpose" })).toBeTruthy();
        expect(fields.getByRole("textbox", { name: "Kilometres" })).toBeTruthy();
        expect(fields.getByText("€0.50 per km")).toBeTruthy();
      });

      it("starts on the entry date the page names", async () => {
        mocked.yearPage.mockResolvedValue(yearPage({ entryDate: "2026-12-31", kennzahlen: [kennzahlView({ key: "trips", add: "trip", label: "Business trips", rate: "€0.50 per km" })] }));
        useStore.setState({ route: { page: "year", year: 2026 } });
        renderWithQuery(<Routed />);
        await screen.findByText("Draft · 1 invoice missing");
        await userEvent.click(screen.getByRole("button", { name: "+ Trip" }));

        expect(group("Add a trip to Business trips").getByLabelText<HTMLInputElement>("Date").value).toBe("2026-12-31");
      });

      it("closes the group when + Trip is clicked again", async () => {
        await openTrip();

        await userEvent.click(screen.getByRole("button", { name: "+ Trip" }));

        expect(screen.queryByRole("group", { name: "Add a trip to Business trips" })).toBeNull();
      });

      it("sends the trip, closes the row and shows the label with Undo", async () => {
        mocked.yearEntryAdd.mockResolvedValue("Add trip Linz");
        await openTrip();
        await fillTrip();

        await userEvent.click(group("Add a trip to Business trips").getByRole("button", { name: "Add" }));

        expect(mocked.yearEntryAdd).toHaveBeenCalledWith(2026, { kind: "trip", itemKey: "trips", date: "2026-11-05", km: "312", text: "Linz · client workshop" });
        await vi.waitFor(() => expect(screen.queryByRole("group", { name: "Add a trip to Business trips" })).toBeNull());
        expect(toastMessages()).toEqual(["Add trip Linz"]);
        expect(shownToasts()[0].action?.label).toBe("Undo");
      });

      it("adds on Enter", async () => {
        await openTrip();
        await fillTrip();

        await userEvent.type(group("Add a trip to Business trips").getByRole("textbox", { name: "Kilometres" }), "{Enter}");

        expect(mocked.yearEntryAdd).toHaveBeenCalledWith(2026, expect.objectContaining({ kind: "trip", km: "312" }));
      });

      it("closes on Escape without adding", async () => {
        await openTrip();

        await userEvent.type(group("Add a trip to Business trips").getByRole("textbox", { name: "Kilometres" }), "{Escape}");

        expect(screen.queryByRole("group", { name: "Add a trip to Business trips" })).toBeNull();
        expect(mocked.yearEntryAdd).not.toHaveBeenCalled();
      });

      it("shows only the field's message when the rejection names a field", async () => {
        mocked.yearEntryAdd.mockRejectedValue({ kind: "invalid_input", message: "entry.km: Whole kilometres", code: null, field: { path: "entry.km", message: "Whole kilometres" } });
        await openTrip();

        await userEvent.click(group("Add a trip to Business trips").getByRole("button", { name: "Add" }));

        expect((await screen.findByRole("alert")).textContent).toBe("Whole kilometres");
      });

      it("shows the error under the row and keeps it open when the add is rejected", async () => {
        mocked.yearEntryAdd.mockRejectedValue({ kind: "invalid_input", message: "Enter the kilometres", code: null });
        await openTrip();

        await userEvent.click(group("Add a trip to Business trips").getByRole("button", { name: "Add" }));

        expect((await screen.findByRole("alert")).textContent).toBe("Enter the kilometres");
        expect(screen.getByRole("group", { name: "Add a trip to Business trips" })).toBeTruthy();
        expect(toastMessages()).toEqual([]);
      });
    });

    describe("amount", () => {
      const showAmount = async () => {
        await show({ kennzahlen: [kennzahlView({ key: "other", kz: "722", name: "Other", label: "Other costs", add: "amount" })] });
        await userEvent.click(screen.getByRole("button", { name: "+ Amount" }));
      };
      const name = "Add an amount to Other costs";

      it("opens an inline group with note, amount and a PDF button", async () => {
        await showAmount();

        const fields = group(name);
        expect(fields.getByRole("textbox", { name: "Note" })).toBeTruthy();
        expect(fields.getByRole("textbox", { name: "Amount" })).toBeTruthy();
        expect(fields.getByRole("button", { name: "PDF…" })).toBeTruthy();
      });

      it("sends the amount without evidence when no PDF is chosen", async () => {
        await showAmount();
        await userEvent.type(group(name).getByRole("textbox", { name: "Note" }), "Desk lamp");
        await userEvent.type(group(name).getByRole("textbox", { name: "Amount" }), "29,90");

        await userEvent.click(group(name).getByRole("button", { name: "Add" }));

        expect(mocked.yearEntryAdd).toHaveBeenCalledWith(2026, expect.objectContaining({ kind: "amount", itemKey: "other", amount: "29,90", text: "Desk lamp", evidence: null }));
      });

      it("shows the chosen PDF's file name on the button and sends its token as evidence", async () => {
        mocked.yearEvidenceChoose.mockResolvedValue({ token: "token-1", fileName: "lamp-receipt.pdf" });
        await showAmount();

        await userEvent.click(group(name).getByRole("button", { name: "PDF…" }));

        expect(await group(name).findByRole("button", { name: "lamp-receipt.pdf" })).toBeTruthy();
        await userEvent.type(group(name).getByRole("textbox", { name: "Amount" }), "29,90");
        await userEvent.click(group(name).getByRole("button", { name: "Add" }));
        expect(mocked.yearEntryAdd).toHaveBeenCalledWith(2026, expect.objectContaining({ kind: "amount", evidence: "token-1" }));
      });

      it("keeps PDF… on the button when the file dialog is cancelled", async () => {
        await showAmount();

        await userEvent.click(group(name).getByRole("button", { name: "PDF…" }));

        await vi.waitFor(() => expect(mocked.yearEvidenceChoose).toHaveBeenCalled());
        expect(group(name).getByRole("button", { name: "PDF…" })).toBeTruthy();
      });
    });

    describe("entry rows", () => {
      it.each([
        ["amount", amountRow(), "Delete Example Desk Lamp"],
        ["trip", tripRow(), "Delete Linz · client workshop"],
      ] as const)("deletes a %s row with its Delete button", async (_kind, row, label) => {
        mocked.yearEntryDelete.mockResolvedValue("Delete entry");
        await show({ kennzahlen: [kennzahlView({ rows: [row] })] });

        await userEvent.click(screen.getByRole("button", { name: label }));

        expect(mocked.yearEntryDelete).toHaveBeenCalledWith(2026, row.id);
        await vi.waitFor(() => expect(toastMessages()).toEqual(["Delete entry"]));
      });

      it("reports a rejected delete as an error toast", async () => {
        mocked.yearEntryDelete.mockRejectedValue({ kind: "conflict", message: "Entry is locked", code: null });
        await show({ kennzahlen: [kennzahlView({ rows: [amountRow()] })] });

        await userEvent.click(screen.getByRole("button", { name: "Delete Example Desk Lamp" }));

        await vi.waitFor(() => expect(toastMessages()).toEqual(["Entry is locked"]));
      });

      it("offers neither Delete nor Attach PDF in a closed year", async () => {
        await show({ state: "closed", kennzahlen: [kennzahlView({ rows: [amountRow({ attach: true }), tripRow()] })] });
        await showView("Categories");

        expect(screen.getAllByRole("button", { name: /^Example Desk Lamp|^Linz/ })).toHaveLength(2);
        expect(screen.queryByRole("button", { name: /^Delete / })).toBeNull();
        expect(screen.queryByRole("button", { name: "Attach PDF…" })).toBeNull();
      });

      it("offers no Delete for a document row", async () => {
        await show();

        expect(screen.queryByRole("button", { name: /^Delete / })).toBeNull();
      });

      it("attaches the chosen PDF to an amount row that lacks one", async () => {
        mocked.yearEvidenceChoose.mockResolvedValue({ token: "token-1", fileName: "lamp-receipt.pdf" });
        await show({ kennzahlen: [kennzahlView({ rows: [amountRow({ attach: true })] })] });

        await userEvent.click(screen.getByRole("button", { name: "Attach PDF…" }));

        await vi.waitFor(() => expect(mocked.yearEntryAttach).toHaveBeenCalledWith(2026, "e1", "token-1"));
      });

      it("attaches nothing when the file dialog is cancelled", async () => {
        await show({ kennzahlen: [kennzahlView({ rows: [amountRow({ attach: true })] })] });

        await userEvent.click(screen.getByRole("button", { name: "Attach PDF…" }));

        await vi.waitFor(() => expect(mocked.yearEvidenceChoose).toHaveBeenCalled());
        expect(mocked.yearEntryAttach).not.toHaveBeenCalled();
      });

      it("shows no Attach PDF button on an amount row that has its evidence", async () => {
        await show({ kennzahlen: [kennzahlView({ rows: [amountRow()] })] });

        expect(screen.queryByRole("button", { name: "Attach PDF…" })).toBeNull();
      });

      it("opens the evidence of an amount row that has one", async () => {
        await show({ kennzahlen: [kennzahlView({ rows: [amountRow()] })] });

        await userEvent.click(screen.getByRole("button", { name: /^Example Desk Lamp/ }));

        expect(mocked.yearEvidenceOpen).toHaveBeenCalledWith(2026, "e1");
      });

      it("keeps an amount row without evidence from being opened", async () => {
        await show({ kennzahlen: [kennzahlView({ rows: [amountRow({ attach: true })] })] });

        expect(screen.getByRole<HTMLButtonElement>("button", { name: /^Example Desk Lamp/ }).disabled).toBe(true);
      });

      it("keeps a trip row from being opened", async () => {
        await show({ kennzahlen: [kennzahlView({ rows: [tripRow()] })] });

        expect(screen.getByRole<HTMLButtonElement>("button", { name: /^Linz · client workshop/ }).disabled).toBe(true);
      });
    });

    describe("needs attention", () => {
      it("attaches a PDF to the entry of an attention item that names one", async () => {
        mocked.yearEvidenceChoose.mockResolvedValue({ token: "token-1", fileName: "lamp-receipt.pdf" });
        await show({ attention: [attentionView({ kind: "missing_invoice", title: "Example Desk Lamp", documentId: null, entryId: "e1" })] });

        await userEvent.click(screen.getByRole("button", { name: "Attach PDF…" }));

        await vi.waitFor(() => expect(mocked.yearEntryAttach).toHaveBeenCalledWith(2026, "e1", "token-1"));
        expect(mocked.documentAddChoose).not.toHaveBeenCalled();
      });
    });
  });

  describe("Months", () => {
    const byMonth = () => showView("Months");

    it("shows each month with its total and rows in place of the categories", async () => {
      await show({ months: [monthView({ label: "November", total: "€13.49" }), monthView({ label: "Whole year", total: "€100.00", rows: [yearRow({ id: "d2", title: "Sample Laptop", amount: "€100.00" })] })] });

      await byMonth();

      expect(screen.getByRole("button", { name: "Months" }).getAttribute("aria-pressed")).toBe("true");
      expect(screen.queryByRole("region", { name: "Work books" })).toBeNull();
      const november = within(screen.getByRole("region", { name: "November" }));
      expect(november.getAllByText("€13.49")).toHaveLength(2);
      expect(november.getByRole("button", { name: /Demo Books Ltd/ })).toBeTruthy();
      const wholeYear = within(screen.getByRole("region", { name: "Whole year" }));
      expect(wholeYear.getAllByText("€100.00")).toHaveLength(2);
      expect(wholeYear.getByRole("button", { name: /Sample Laptop/ })).toBeTruthy();
    });

    it("says nothing counts yet when the year has no months", async () => {
      await show({ months: [] });

      await byMonth();

      expect(screen.getByText("Nothing counts in 2026 yet.")).toBeTruthy();
    });

    it("goes back to the categories", async () => {
      await show();
      await byMonth();

      await showView("Categories");

      expect(screen.getByRole("region", { name: "Work books" })).toBeTruthy();
    });
  });

  describe("More menu", () => {
    const openMenu = () => userEvent.click(screen.getByRole("button", { name: "More" }));

    beforeEach(() => {
      mocked.yearCloseCheck.mockResolvedValue({ blockers: [], warnings: [] });
      mocked.yearClose.mockResolvedValue("Close Tax Year 2026");
      mocked.yearReopen.mockResolvedValue("Reopen Tax Year 2026");
      mocked.yearOpenSnapshot.mockResolvedValue(undefined);
    });

    it("opens under the button as a menu named after the year", async () => {
      await show();

      await openMenu();

      expect(screen.getByRole("menu", { name: "Tax Year 2026" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "More" }).getAttribute("aria-expanded")).toBe("true");
    });

    it("closes on Escape without choosing a row", async () => {
      await show();
      await openMenu();

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("menu")).toBeNull();
      expect(useStore.getState().route).toEqual({ page: "year", year: 2026 });
    });

    it("closes on a press outside the menu", async () => {
      await show();
      await openMenu();

      await userEvent.click(screen.getByText("Work costs 2026"));

      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("closes when its button is clicked again", async () => {
      await show();
      await openMenu();

      await openMenu();

      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("opens the Log of the year", async () => {
      await show();
      await openMenu();

      await userEvent.click(screen.getByRole("menuitem", { name: "Log" }));

      expect(useStore.getState().route).toEqual({ page: "log", year: 2026 });
    });

    it("opens the Archive of the year and shows how many documents it holds", async () => {
      await show({ archived: 3 });
      await openMenu();
      const archive = screen.getByRole("menuitem", { name: /^Archive/ });
      expect(within(archive).getByText("3")).toBeTruthy();

      await userEvent.click(archive);

      expect(useStore.getState().route).toEqual({ page: "archive", year: 2026 });
    });

    it("opens the rules of the year in Settings and closes the menu", async () => {
      await show();
      await openMenu();

      await userEvent.click(screen.getByRole("menuitem", { name: "Tax Rules…" }));

      expect(mocked.settingsShow).toHaveBeenCalledWith("taxrules/2026");
      expect(screen.queryByRole("menu")).toBeNull();
    });

    const itemNames = () => screen.getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s*\d+$/, ""));
    const toastMessages = () => shownToasts().map((t) => t.message);

    describe("of an open year", () => {
      it("lists Log, Archive, Export Tax Year, Tax Rules and Close Year", async () => {
        await show({ archived: 3 });
        await openMenu();

        expect(itemNames()).toEqual(["Choose Categories…", "Log", "Archive", "Export Tax Year…", "Tax Rules…", "Close Year…"]);
      });

      it("opens the Categories sheet of the year with a switch per category and closes it with Done", async () => {
        mocked.yearCategories.mockResolvedValue([categoryChoice(), categoryChoice({ key: "union", label: "Union dues", examples: null, shown: false })]);
        await show();
        await openMenu();

        await userEvent.click(screen.getByRole("menuitem", { name: "Choose Categories…" }));

        const sheet = within(await screen.findByRole("dialog", { name: "Categories for 2026" }));
        expect(mocked.yearCategories).toHaveBeenCalledWith(2026);
        expect((await sheet.findByRole<HTMLInputElement>("switch", { name: "Work books" })).checked).toBe(true);
        expect(sheet.getByRole<HTMLInputElement>("switch", { name: "Union dues" }).checked).toBe(false);
        expect(screen.queryByRole("menu")).toBeNull();

        await userEvent.click(sheet.getByRole("button", { name: "Done" }));
        expect(screen.queryByRole("dialog")).toBeNull();
      });

      it("offers neither Reopen Year nor Open Snapshot PDF", async () => {
        await show();
        await openMenu();

        expect(screen.queryByRole("menuitem", { name: "Reopen Year…" })).toBeNull();
        expect(screen.queryByRole("menuitem", { name: "Open Snapshot PDF" })).toBeNull();
      });
    });

    describe("of a closed year", () => {
      const showClosed = async () => {
        await show({ state: "closed" });
        await openMenu();
      };

      it("says in the hero line that the year is closed and read-only", async () => {
        await show({ state: "closed" });

        expect(screen.getByText(/Closed, read-only/)).toBeTruthy();
      });

      it("lists Open Snapshot PDF and Reopen Year but no Close Year", async () => {
        await showClosed();

        expect(itemNames()).toEqual(["Choose Categories…", "Log", "Archive", "Export Tax Year…", "Tax Rules…", "Open Snapshot PDF", "Reopen Year…"]);
      });

      it("opens the snapshot PDF of the year", async () => {
        await showClosed();

        await userEvent.click(screen.getByRole("menuitem", { name: "Open Snapshot PDF" }));

        expect(mocked.yearOpenSnapshot).toHaveBeenCalledWith(2026);
      });

      it("reports a snapshot that cannot be opened as an error toast", async () => {
        mocked.yearOpenSnapshot.mockRejectedValue({ kind: "not_found", message: "No snapshot", code: null });
        await showClosed();

        await userEvent.click(screen.getByRole("menuitem", { name: "Open Snapshot PDF" }));

        await vi.waitFor(() => expect(toastMessages()).toEqual(["No snapshot"]));
      });

      it("reopens the year after the confirmation and shows the label with Undo", async () => {
        mocked.yearReopen.mockResolvedValue("Reopen Tax Year 2026");
        await showClosed();
        mountConfirmHost();

        await userEvent.click(screen.getByRole("menuitem", { name: "Reopen Year…" }));
        await vi.waitFor(() => expect(openQuestion()?.title).toBe("Reopen Tax Year 2026?"));
        expect(mocked.yearReopen).not.toHaveBeenCalled();
        answerQuestion(true);

        await vi.waitFor(() => expect(toastMessages()).toEqual(["Reopen Tax Year 2026"]));
        expect(mocked.yearReopen).toHaveBeenCalledWith(2026);
        expect(shownToasts()[0].action?.label).toBe("Undo");
      });

      it("keeps the confirmation open with Rust's message and no toast when reopening is refused", async () => {
        mocked.yearReopen.mockRejectedValue({ kind: "invalid_input", message: "Year 2027 is already started", code: null });
        await showClosed();
        mountConfirmHost();

        await userEvent.click(screen.getByRole("menuitem", { name: "Reopen Year…" }));
        await vi.waitFor(() => expect(openQuestion()).not.toBeNull());
        answerQuestion(true);

        expect(await within(screen.getByRole("alertdialog")).findByText("Year 2027 is already started")).toBeTruthy();
        expect(toastMessages()).toEqual([]);
      });

      it("reopens nothing when the confirmation is cancelled", async () => {
        await showClosed();
        mountConfirmHost();

        await userEvent.click(screen.getByRole("menuitem", { name: "Reopen Year…" }));
        await vi.waitFor(() => expect(openQuestion()).not.toBeNull());
        answerQuestion(false);

        await vi.waitFor(() => expect(openQuestion()).toBeNull());
        expect(mocked.yearReopen).not.toHaveBeenCalled();
        expect(toastMessages()).toEqual([]);
      });
    });

    describe("Export Tax Year", () => {
      const openSheet = async () => {
        await show();
        await openMenu();
        await userEvent.click(screen.getByRole("menuitem", { name: "Export Tax Year…" }));
        return within(await screen.findByRole("dialog", { name: "Export Tax Year 2026" }));
      };

      it("opens the Export sheet of the tax year and closes the menu", async () => {
        await openSheet();

        expect(screen.queryByRole("menu")).toBeNull();
      });

      it("exports the tax year and says so when the sheet is confirmed", async () => {
        const sheet = await openSheet();

        await userEvent.click(sheet.getByRole("button", { name: "Export…" }));

        await vi.waitFor(() => expect(toastMessages()).toEqual(["Exported Tax Year 2026"]));
        expect(mocked.yearExport).toHaveBeenCalledWith(2026, { receipts: false, others: false, notes: false });
      });
    });

    describe("Close Year", () => {
      const openSheet = async () => {
        await show();
        await openMenu();
        await userEvent.click(screen.getByRole("menuitem", { name: "Close Year…" }));
        return within(await screen.findByRole("dialog", { name: "Close Tax Year 2026?" }));
      };

      it("opens the sheet and closes the menu", async () => {
        await openSheet();

        expect(screen.queryByRole("menu")).toBeNull();
      });

      it("lists the blockers and warnings of the check", async () => {
        mocked.yearCloseCheck.mockResolvedValue({ blockers: ["1 invoice is missing"], warnings: ["Question unanswered: Days worked from home"] });

        const sheet = await openSheet();

        expect(await sheet.findByText("1 invoice is missing")).toBeTruthy();
        expect(sheet.getByText("Question unanswered: Days worked from home")).toBeTruthy();
        expect(mocked.yearCloseCheck).toHaveBeenCalledWith(2026);
      });

      it("disables Close Year and says what to do first while something blocks", async () => {
        mocked.yearCloseCheck.mockResolvedValue({ blockers: ["1 invoice is missing"], warnings: [] });

        const sheet = await openSheet();

        await sheet.findByText("1 invoice is missing");
        expect(sheet.getByRole<HTMLButtonElement>("button", { name: "Close Year" }).disabled).toBe(true);
        expect(sheet.getByText("Finish these first, then close the year.")).toBeTruthy();
      });

      it("keeps Close Year enabled when there are only warnings", async () => {
        mocked.yearCloseCheck.mockResolvedValue({ blockers: [], warnings: ["Question unanswered: Days worked from home"] });

        const sheet = await openSheet();

        await sheet.findByText("Question unanswered: Days worked from home");
        expect(sheet.getByRole<HTMLButtonElement>("button", { name: "Close Year" }).disabled).toBe(false);
        expect(sheet.queryByText("Finish these first, then close the year.")).toBeNull();
      });

      it("says everything is in place when nothing blocks or warns", async () => {
        const sheet = await openSheet();

        expect(await sheet.findByText("Everything is in place")).toBeTruthy();
        expect(sheet.queryByText("Finish these first, then close the year.")).toBeNull();
      });

      it("closes the year, the sheet, and shows the label with Undo", async () => {
        mocked.yearClose.mockResolvedValue("Close Tax Year 2026");
        const sheet = await openSheet();
        await sheet.findByText("Everything is in place");

        await userEvent.click(sheet.getByRole("button", { name: "Close Year" }));

        expect(mocked.yearClose).toHaveBeenCalledWith(2026);
        await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
        expect(toastMessages()).toEqual(["Close Tax Year 2026"]);
        expect(shownToasts()[0].action?.label).toBe("Undo");
      });

      it("shows a rejection in the sheet and keeps it open", async () => {
        mocked.yearClose.mockRejectedValue({ kind: "conflict", message: "An invoice is still missing", code: null });
        const sheet = await openSheet();
        await sheet.findByText("Everything is in place");

        await userEvent.click(sheet.getByRole("button", { name: "Close Year" }));

        expect((await sheet.findByRole("alert")).textContent).toBe("An invoice is still missing");
        expect(screen.getByRole("dialog", { name: "Close Tax Year 2026?" })).toBeTruthy();
        expect(toastMessages()).toEqual([]);
      });

      it("closes the sheet on Cancel without closing the year", async () => {
        const sheet = await openSheet();

        await userEvent.click(sheet.getByRole("button", { name: "Cancel" }));

        expect(screen.queryByRole("dialog")).toBeNull();
        expect(mocked.yearClose).not.toHaveBeenCalled();
      });
    });
  });
});

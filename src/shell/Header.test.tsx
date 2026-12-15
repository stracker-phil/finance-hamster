import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { MenuHost } from "../components/MenuHost";
import { Modal } from "../components/Modal";
import { HOME, type Route } from "../state/route";
import { useStore } from "../state/store";
import { addPreview } from "../test/documents";
import { mountCommandHandlers } from "../test/commandHandlers";
import { PdfCoversProbe } from "../test/PdfCoversProbe";
import { renderWithQuery } from "../test/renderWithQuery";
import { subscriptionForm } from "../test/subscriptions";
import { elsewhere } from "../test/year";
import { Header } from "./Header";

const mocked = vi.mocked(api, true);

const YEAR: Route = { page: "year", year: 2026 };

const field = (name: string) => screen.getByRole("textbox", { name });

function renderHeader(route: Route = YEAR) {
  renderWithQuery(
    <>
      <Header route={route} title={{ title: "Header" }} />
      <MenuHost />
    </>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.getState().noteScroll(0);
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", scroll: 0, paletteOpen: false, paletteQuery: "",subscriptionSheet: null });
  mocked.searchElsewhere.mockResolvedValue([]);
  mocked.listCommands.mockResolvedValue([]);
  useStore.setState({ addPreview: null, addKind: "invoice" });
  mountCommandHandlers();
});

describe("Header crumb", () => {
  const payslip: Route = { page: "payslip", payslipId: "ps-1" };
  const invoice: Route = { page: "document", documentId: "doc-1", year: 2026 };

  it.each<[string, Route]>([
    ["Today", HOME],
    ["Documents", { page: "documents" }],
    ["Tax year 2026", YEAR],
  ])("is not shown on the sidebar page or year page %s", (_name, route) => {
    useStore.setState({ route });
    renderHeader(route);

    expect(screen.queryByRole("button", { name: /^Back to/ })).toBeNull();
  });

  it("names Documents on a payslip opened from Documents", () => {
    useStore.getState().navigate({ page: "documents" });
    useStore.getState().navigate(payslip);
    renderHeader(payslip);

    expect(screen.getByRole("button", { name: "Back to Documents" })).toBeTruthy();
  });

  it("names the tax year on a document opened from it", () => {
    useStore.setState({ route: YEAR });
    useStore.getState().navigate(invoice);
    renderHeader(invoice);

    expect(screen.getByRole("button", { name: "Back to Tax year 2026" })).toBeTruthy();
  });

  it("names the parent page on a nested page without history", () => {
    useStore.setState({ route: payslip });
    renderHeader(payslip);

    expect(screen.getByRole("button", { name: "Back to Documents" })).toBeTruthy();
  });

  it("restores the filter and scroll of the page it was opened from when clicked, as Esc does", async () => {
    useStore.getState().navigate({ page: "documents" });
    useStore.getState().setFilter("jan");
    useStore.getState().noteScroll(420);
    useStore.getState().navigate(payslip);
    renderHeader(payslip);

    await userEvent.click(screen.getByRole("button", { name: "Back to Documents" }));

    expect(useStore.getState()).toMatchObject({ route: { page: "documents" }, filter: "jan", scroll: 420 });
  });

  it("leads to the parent page when clicked without history", async () => {
    useStore.setState({ route: payslip });
    renderHeader(payslip);

    await userEvent.click(screen.getByRole("button", { name: "Back to Documents" }));

    expect(useStore.getState().route).toEqual({ page: "documents", tab: "payslips" });
  });
});

describe("Header trailing control", () => {
  const follows = (first: HTMLElement, second: HTMLElement) => (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

  it("sits before the filter field and the New button, after the title", () => {
    renderWithQuery(<Header route={YEAR} title={{ title: "Header" }} trailing={<div role="group" aria-label="Steps" />} />);

    const steps = screen.getByRole("group", { name: "Steps" });
    expect(follows(screen.getByRole("heading", { level: 1 }), steps)).toBe(true);
    expect(follows(steps, field("Filter this tax year"))).toBe(true);
    expect(follows(steps, screen.getByRole("button", { name: /New/ }))).toBe(true);
  });

  it("leaves the filter field and the New button in the header without one", () => {
    renderHeader();

    expect(field("Filter this tax year")).toBeTruthy();
    expect(screen.getByRole("button", { name: /New/ })).toBeTruthy();
    expect(screen.queryByRole("group")).toBeNull();
  });
});

describe("Header New menu", () => {
  const newButton = () => screen.getByRole("button", { name: /New/ });
  const openNew = async () => {
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    await userEvent.click(newButton());
  };

  beforeEach(() => {
    mocked.listCommands.mockResolvedValue([
      { id: "statement:import", title: "Import Statement…", shortcut: null, binding: null, defaultBinding: null },
      { id: "document:add", title: "Add Invoice PDF…", shortcut: null, binding: null, defaultBinding: null },
      { id: "payslip:add", title: "Add Payslip…", shortcut: null, binding: null, defaultBinding: null },
      { id: "other:add", title: "Add Other Document…", shortcut: null, binding: null, defaultBinding: null },
      { id: "subscription:new", title: "New Subscription", shortcut: null, binding: null, defaultBinding: null },
    ]);
  });

  it("lists the creation commands with the shortcut the command has now", async () => {
    mocked.listCommands.mockResolvedValue([
      { id: "statement:import", title: "Import Statement…", shortcut: "⌘I", binding: "Mod+I", defaultBinding: "Mod+I" },
      { id: "document:add", title: "Add Invoice PDF…", shortcut: "⌥⌘O", binding: "Mod+Alt+O", defaultBinding: null },
      { id: "payslip:add", title: "Add Payslip…", shortcut: "⌥⌘P", binding: "Mod+Alt+P", defaultBinding: null },
      { id: "other:add", title: "Add Other Document…", shortcut: null, binding: null, defaultBinding: null },
      { id: "subscription:new", title: "New Subscription", shortcut: null, binding: null, defaultBinding: null },
    ]);
    renderHeader();

    await openNew();

    const menu = screen.getByRole("menu", { name: "New" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent)).toEqual(["Import Statement… ⌘I", "Add Invoice PDF… ⌥⌘O", "Add Payslip… ⌥⌘P", "Add Other Document…", "New Subscription"]);
    expect(newButton().getAttribute("aria-expanded")).toBe("true");
  });

  it("lists only the creation commands Rust knows, in its own titles", async () => {
    mocked.listCommands.mockResolvedValue([
      { id: "payslip:add", title: "Add Gehaltszettel…", shortcut: null, binding: null, defaultBinding: null },
      { id: "go:today", title: "Go to Today", shortcut: "⌘1", binding: "Mod+1", defaultBinding: "Mod+1" },
    ]);
    renderHeader();

    await openNew();

    expect(within(screen.getByRole("menu", { name: "New" })).getAllByRole("menuitem").map((i) => i.textContent)).toEqual(["Add Gehaltszettel…"]);
  });

  it.each([
    ["Add Invoice PDF…", "invoice"],
    ["Add Payslip…", "payslip"],
    ["Add Other Document…", "other"],
  ] as const)("asks for a PDF and opens the Add sheet on %s's kind when its row is chosen", async (name, kind) => {
    const preview = addPreview();
    mocked.documentAddChoose.mockResolvedValue(preview);
    renderHeader();
    await openNew();

    await userEvent.click(screen.getByRole("menuitem", { name }));

    expect(screen.queryByRole("menu")).toBeNull();
    await vi.waitFor(() => expect(useStore.getState().addPreview).toEqual(preview));
    expect(useStore.getState().addKind).toBe(kind);
  });

  it("asks for a new subscription when its row is chosen, and closes the menu", async () => {
    mocked.subscriptionNewForm.mockResolvedValue(subscriptionForm());
    renderHeader();
    await openNew();

    await userEvent.click(screen.getByRole("menuitem", { name: "New Subscription" }));

    expect(screen.queryByRole("menu")).toBeNull();
    expect(useStore.getState().subscriptionSheet).not.toBeNull();
  });

  it("closes on Escape and returns the focus to the New button", async () => {
    renderHeader();
    await openNew();

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(newButton());
    expect(newButton().getAttribute("aria-expanded")).toBe("false");
  });

  it("closes on a press outside the menu", async () => {
    renderHeader();
    await openNew();

    await userEvent.click(screen.getByRole("heading", { level: 1 }));

    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("Header filter field", () => {
  describe("matches elsewhere", () => {
    it("lists each match with its place and the Search everywhere entry while typing", async () => {
      mocked.searchElsewhere.mockResolvedValue([elsewhere(), elsewhere({ label: "4 lines", place: "Private", target: { page: "account", accountId: "acc-1" } })]);
      renderHeader();

      await userEvent.type(field("Filter this tax year"), "pixel");

      const menu = await screen.findByRole("menu", { name: "Matches elsewhere" });
      expect(await screen.findByRole("menuitem", { name: /Pixelforge Ltd\. invoice/ })).toBeTruthy();
      expect(screen.getByRole("menuitem", { name: /4 lines/ })).toBeTruthy();
      expect(screen.getByText("Tax year 2026")).toBeTruthy();
      expect(screen.getByRole("menuitem", { name: /Search everywhere/ })).toBeTruthy();
      expect(menu.textContent).toContain("⌘↩");
      expect(mocked.searchElsewhere).toHaveBeenLastCalledWith("pixel");
    });

    it("offers only Search everywhere when nothing matches", async () => {
      renderHeader();

      await userEvent.type(field("Filter this tax year"), "zzz");

      expect(await screen.findByRole("menuitem", { name: /Search everywhere/ })).toBeTruthy();
      expect(screen.getAllByRole("menuitem")).toHaveLength(1);
      expect(screen.queryByText("Matches elsewhere")).toBeNull();
    });

    it("shows no menu while the field is empty", async () => {
      renderHeader();

      await userEvent.click(field("Filter this tax year"));

      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("closes the menu when the field loses focus", async () => {
      renderHeader();
      await userEvent.type(field("Filter this tax year"), "pixel");
      await screen.findByRole("menu", { name: "Matches elsewhere" });

      await userEvent.tab();

      expect(screen.queryByRole("menu", { name: "Matches elsewhere" })).toBeNull();
    });

    it("lets clicks on the PDF preview through while the menu shows and sends the uncovered state once it closes", async () => {
      renderWithQuery(
        <>
          <PdfCoversProbe />
          <Header route={YEAR} title={{ title: "Header" }} />
        </>,
      );
      await userEvent.type(field("Filter this tax year"), "pixel");
      await screen.findByRole("menu", { name: "Matches elsewhere" });
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ hidden: false, clickThrough: true })));

      await userEvent.tab();

      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: false, holes: [], clickThrough: false }));
    });

    it("keeps the preview hidden under a sheet and closes the menu alone on Escape, leaving the sheet", async () => {
      renderWithQuery(
        <>
          <PdfCoversProbe />
          <Header route={YEAR} title={{ title: "Header" }} />
          <Modal onClose={() => {}} labelledBy="title">
            <h2 id="title">Sheet</h2>
          </Modal>
        </>,
      );
      await userEvent.type(field("Filter this tax year"), "pixel");
      await screen.findByRole("menu", { name: "Matches elsewhere" });
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith(expect.objectContaining({ hidden: true, clickThrough: true })));

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("menu", { name: "Matches elsewhere" })).toBeNull();
      expect(screen.getByRole("dialog", { name: "Sheet" })).toBeTruthy();
      await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: true, holes: [], clickThrough: false }));
    });

    it.each([
      ["a document", elsewhere({ label: "Pixelforge Ltd. invoice" }), { page: "document", documentId: "doc-9", year: 2026 }],
      ["the invoices tab", elsewhere({ label: "3 documents", place: "All documents", target: { page: "documents", tab: "invoices" } }), { page: "documents", tab: "invoices" }],
      ["the statements tab", elsewhere({ label: "3 statements", place: "All statements", target: { page: "documents", tab: "statements" } }), { page: "documents", tab: "statements" }],
      ["a statement", elsewhere({ label: "Nr. 010/2026", place: "Private", target: { page: "statement", statementId: "st-10" } }), { page: "statement", statementId: "st-10" }],
      ["a payslip", elsewhere({ label: "Payslip July 2026", place: "Payslips", target: { page: "payslip", payslipId: "ps-7" } }), { page: "payslip", payslipId: "ps-7" }],
      ["an other document", elsewhere({ label: "Demo Lease", place: "Other", target: { page: "other", otherId: "other-1" } }), { page: "other", otherId: "other-1" }],
      ["an account", elsewhere({ label: "4 lines", place: "Private", target: { page: "account", accountId: "acc-1" } }), { page: "account", accountId: "acc-1" }],
    ])("opens %s when its match is clicked", async (_, match, route) => {
      mocked.searchElsewhere.mockResolvedValue([match]);
      renderHeader();
      await userEvent.type(field("Filter this tax year"), "pixel");

      await userEvent.click(await screen.findByRole("menuitem", { name: new RegExp(match.label.replace(".", "\\.")) }));

      expect(useStore.getState().route).toEqual(route);
    });

    it("opens the palette with the text when Search everywhere is clicked", async () => {
      renderHeader();
      await userEvent.type(field("Filter this tax year"), "pixel");

      await userEvent.click(await screen.findByRole("menuitem", { name: /Search everywhere/ }));

      expect(useStore.getState().paletteOpen).toBe(true);
      expect(useStore.getState().paletteQuery).toBe("pixel");
    });
  });

  describe("keyboard", () => {
    it("opens the palette with the text on ⌘Enter", async () => {
      renderHeader();
      await userEvent.type(field("Filter this tax year"), "pixel");

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(useStore.getState().paletteOpen).toBe(true);
      expect(useStore.getState().paletteQuery).toBe("pixel");
    });

    it("keeps Enter on a page with its own filter to filtering", async () => {
      renderHeader();

      await userEvent.type(field("Filter this tax year"), "pixel{Enter}");

      expect(useStore.getState().paletteOpen).toBe(false);
    });

    it("opens the palette on plain Enter where the field searches everywhere", async () => {
      renderHeader({ page: "today" });

      await userEvent.type(field("Search everywhere"), "pixel{Enter}");

      expect(useStore.getState().paletteOpen).toBe(true);
      expect(useStore.getState().paletteQuery).toBe("pixel");
    });

    it("does not open the palette on Enter without text", async () => {
      renderHeader({ page: "today" });

      await userEvent.type(field("Search everywhere"), "  {Enter}");

      expect(useStore.getState().paletteOpen).toBe(false);
    });

    it("clears the filter on Escape", async () => {
      renderHeader();
      await userEvent.type(field("Filter this tax year"), "pixel");

      await userEvent.keyboard("{Escape}");

      expect(useStore.getState().filter).toBe("");
      expect((field("Filter this tax year") as HTMLInputElement).value).toBe("");
    });
  });
});

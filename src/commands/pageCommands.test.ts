import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { openMenu, runPageCommand, runVia, setUsageRecorder, shownToasts, type UsageEvent } from "@burrow/ui";
import { act, render, screen, waitFor } from "@testing-library/react";
import { createElement, Fragment, type ReactNode } from "react";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { MenuHost } from "../components/MenuHost";
import { Modal } from "../components/Modal";
import { queryClient } from "../queries/queryClient";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { events } from "../test/apiMock";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { addPreview } from "../test/documents";
import { settings } from "../test/settings";
import { mountCommandHandlers } from "../test/commandHandlers";

const mocked = vi.mocked(api, true);

/** Sends a command the way Rust does: a menu, a shortcut, the palette or the CLI. */
async function send(id: string) {
  await waitFor(() => expect(events.listening("run_command")).toBeGreaterThan(0));
  events.emit("run_command", id);
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.listen.mockImplementation(events.listen);
  useStore.setState({ route: HOME, back: [], forward: [], addPreview: null, addKind: "invoice", documentsTab: "invoices", statementsYear: null, paletteOpen: false });
  mocked.updateSettings.mockResolvedValue(settings());
  mountCommandHandlers();
});

afterEach(() => {
  Reflect.deleteProperty(document, "execCommand");
});

const openSheet = (control: ReactNode) =>
  render(createElement(Modal, { onClose: () => {}, labelledBy: "sheet-title", children: createElement(Fragment, null, createElement("h2", { id: "sheet-title" }, "Sheet"), control) }));

describe("the page commands", () => {
  it("opens the Review page for go:review", () => {
    runPageCommand("go:review");

    expect(useStore.getState().route).toEqual({ page: "review" });
  });

  it("carries out the command Rust sends by its id", async () => {
    await send("go:review");

    expect(useStore.getState().route).toEqual({ page: "review" });
  });

  it.each([
    ["go:today", { page: "today" }],
    ["go:subscriptions", { page: "subscriptions" }],
    ["go:statements", { page: "statements" }],
    ["go:documents", { page: "documents", tab: "invoices" }],
  ] as const)("lands on the sidebar page for %s", (id, route) => {
    useStore.setState({ route: { page: "review" } });

    runPageCommand(id);

    expect(useStore.getState().route).toEqual(route);
  });

  it("lands on the tab Documents showed last for go:documents", () => {
    useStore.setState({ documentsTab: "payslips" });

    runPageCommand("go:documents");

    expect(useStore.getState().route).toEqual({ page: "documents", tab: "payslips" });
  });

  describe("in the usage log", () => {
    const recorded: UsageEvent[] = [];

    beforeEach(() => {
      recorded.length = 0;
      setUsageRecorder((event) => void recorded.push(event));
    });

    afterEach(() => setUsageRecorder(null));

    it("records a command run directly as pressed by its key", () => {
      runPageCommand("go:review");

      expect(recorded).toEqual([{ event: "command", id: "go:review", via: "key" }]);
    });

    it("records a command run from a button with that origin", () => {
      runVia("button", () => runPageCommand("go:review"));

      expect(recorded).toEqual([{ event: "command", id: "go:review", via: "button" }]);
    });

    it("records nothing for a command Rust sends, since Rust recorded it", async () => {
      await send("go:review");

      expect(useStore.getState().route).toEqual({ page: "review" });
      expect(recorded).toEqual([]);
    });
  });

  describe("a command without a page handler", () => {
    it("changes nothing, and a failing log call is no error", async () => {
      mocked.logFrontendError.mockRejectedValueOnce({ kind: "io", message: "No log", code: null });

      await send("view:unknown");

      expect(useStore.getState().route).toEqual(HOME);
    });
  });

  describe("while a sheet is open", () => {
    beforeEach(() => {
      useStore.setState({ route: { page: "review" } });
    });

    it("holds back go:today sent by Rust", async () => {
      openSheet(createElement("button", null, "Cancel"));

      await send("go:today");

      expect(useStore.getState().route).toEqual({ page: "review" });
    });

    it("holds back commands that are not Go commands", async () => {
      openSheet(createElement("button", null, "Cancel"));

      await send("palette:open");

      expect(useStore.getState().paletteOpen).toBe(false);
    });

    it("does not undo the newest change while focus is on a button", async () => {
      openSheet(createElement("button", null, "Cancel"));
      screen.getByRole("button", { name: "Cancel" }).focus();
      mocked.undo.mockResolvedValue("Added invoice");

      await send("edit:undo");

      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(mocked.undo).not.toHaveBeenCalled();
      expect(shownToasts()).toEqual([]);
    });

    it("undoes the typing, not the newest change, while focus is in a text field", async () => {
      const execCommand = vi.fn();
      Object.defineProperty(document, "execCommand", { value: execCommand, configurable: true });
      openSheet(createElement("input", { "aria-label": "Name" }));
      screen.getByRole("textbox", { name: "Name" }).focus();

      await send("edit:undo");

      expect(execCommand).toHaveBeenCalledWith("undo");
      expect(mocked.undo).not.toHaveBeenCalled();
    });
  });

  describe("while a menu is open", () => {
    it("holds back go:today", async () => {
      useStore.setState({ route: { page: "review" } });
      render(createElement(MenuHost));
      act(() => openMenu([{ text: "Row" }], { x: 0, y: 0 }));

      await send("go:today");

      expect(useStore.getState().route).toEqual({ page: "review" });
    });
  });

  describe("with nothing covering the page", () => {
    it("runs commands that are not Go commands", () => {
      runPageCommand("palette:open");

      expect(useStore.getState().paletteOpen).toBe(true);
    });
  });

  describe("edit:undo outside a text field", () => {
    it("says what was undone in a success toast", async () => {
      mocked.undo.mockResolvedValue("Added invoice");

      runPageCommand("edit:undo");

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "success", message: "Undid Added invoice" }]));
    });

    it("tells in an info toast when there is nothing to undo", async () => {
      mocked.undo.mockResolvedValue(null);

      runPageCommand("edit:undo");

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "info", message: "Nothing to undo" }]));
    });

    it("reports a failing undo as an error toast", async () => {
      mocked.undo.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

      runPageCommand("edit:undo");

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Disk full" }]));
    });
  });

  describe("go:year:*", () => {
    const taxYears = [2027, 2026, 2025].map((year) => ({ year, state: "open" as const, ruleset: `${year} v1` }));

    beforeEach(() => {
      queryClient.clear();
      mocked.listTaxYears.mockResolvedValue(taxYears);
    });

    it.each([
      ["go:year:newest", 2027],
      ["go:year:second", 2026],
      ["go:year:third", 2025],
    ])("opens the tax year at that place of the newest-first list for %s", async (id, year) => {
      runPageCommand(id);

      await vi.waitFor(() => expect(useStore.getState().route).toEqual({ page: "year", year }));
    });

    it("changes nothing when there are fewer tax years", async () => {
      mocked.listTaxYears.mockResolvedValue(taxYears.slice(0, 1));

      runPageCommand("go:year:second");

      await vi.waitFor(() => expect(mocked.listTaxYears).toHaveBeenCalled());
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(useStore.getState().route).toEqual(HOME);
    });
  });

  describe("year:*", () => {
    const taxYears = [
      { year: 2027, state: "open" as const, ruleset: "2027 v1" },
      { year: 2026, state: "closed" as const, ruleset: "2026 v1" },
      { year: 2025, state: "open" as const, ruleset: "2025 v1" },
    ];
    const toasts = () => shownToasts().map((t) => ({ kind: t.kind, message: t.message }));

    beforeEach(() => {
      queryClient.clear();
      useStore.setState({ yearSheet: null });
      mocked.listTaxYears.mockResolvedValue(taxYears);
      mocked.yearOpenSnapshot.mockResolvedValue(undefined);
      mocked.yearReopen.mockResolvedValue("Reopen Tax Year 2026");
      mocked.settingsShow.mockResolvedValue(undefined);
    });

    describe("the tax year in view", () => {
      it.each([
        ["a year page", { page: "year", year: 2025 }, 2025],
        ["a log page", { page: "log", year: 2025 }, 2025],
        ["an archive page", { page: "archive", year: 2025 }, 2025],
        ["a document opened from a year", { page: "document", documentId: "doc-1", year: 2025 }, 2025],
        ["a document opened from Documents", { page: "document", documentId: "doc-1", year: null }, 2027],
        ["the Today page", { page: "today" }, 2027],
        ["a year the list does not know", { page: "year", year: 1999 }, 2027],
      ] as const)("is the one of %s for year:log", async (_name, route, year) => {
        useStore.setState({ route });

        runPageCommand("year:log");

        await vi.waitFor(() => expect(useStore.getState().route).toEqual({ page: "log", year }));
      });
    });

    it("opens the archive of the year in view for year:archive", async () => {
      useStore.setState({ route: { page: "year", year: 2026 } });

      runPageCommand("year:archive");

      await vi.waitFor(() => expect(useStore.getState().route).toEqual({ page: "archive", year: 2026 }));
    });

    it("sets the export sheet of the year in view for year:export", async () => {
      useStore.setState({ route: { page: "year", year: 2026 } });

      runPageCommand("year:export");

      await vi.waitFor(() => expect(useStore.getState().yearSheet).toEqual({ kind: "export", year: 2026 }));
    });

    it("sets the export sheet of the newest year for year:export outside a year", async () => {
      runPageCommand("year:export");

      await vi.waitFor(() => expect(useStore.getState().yearSheet).toEqual({ kind: "export", year: 2027 }));
    });

    it("opens the rules of the year in view in Settings for year:ruleset", async () => {
      useStore.setState({ route: { page: "year", year: 2026 } });

      runPageCommand("year:ruleset");

      await vi.waitFor(() => expect(mocked.settingsShow).toHaveBeenCalledWith("taxrules/2026"));
    });

    it("sets the categories sheet of the year in view for year:categories", async () => {
      useStore.setState({ route: { page: "year", year: 2025 } });

      runPageCommand("year:categories");

      await vi.waitFor(() => expect(useStore.getState().yearSheet).toEqual({ kind: "categories", year: 2025 }));
    });

    it("sets the categories sheet of the newest year for year:categories outside a year", async () => {
      runPageCommand("year:categories");

      await vi.waitFor(() => expect(useStore.getState().yearSheet).toEqual({ kind: "categories", year: 2027 }));
    });

    describe("year:close", () => {
      it("sets the close sheet for an open year", async () => {
        useStore.setState({ route: { page: "year", year: 2025 } });

        runPageCommand("year:close");

        await vi.waitFor(() => expect(useStore.getState().yearSheet).toEqual({ kind: "close", year: 2025 }));
      });

      it("shows an error toast and no sheet for a closed year", async () => {
        useStore.setState({ route: { page: "year", year: 2026 } });

        runPageCommand("year:close");

        await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "Tax Year 2026 is closed" }]));
        expect(useStore.getState().yearSheet).toBeNull();
      });
    });

    describe("year:snapshot", () => {
      it("opens the snapshot PDF of a closed year", async () => {
        useStore.setState({ route: { page: "year", year: 2026 } });

        runPageCommand("year:snapshot");

        await vi.waitFor(() => expect(mocked.yearOpenSnapshot).toHaveBeenCalledWith(2026));
      });

      it("shows an error toast and opens nothing for an open year", async () => {
        useStore.setState({ route: { page: "year", year: 2025 } });

        runPageCommand("year:snapshot");

        await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "Tax Year 2025 isn't closed" }]));
        expect(mocked.yearOpenSnapshot).not.toHaveBeenCalled();
      });
    });

    describe("year:reopen", () => {
      beforeEach(() => {
        mountConfirmHost();
      });

      it("asks for confirmation for a closed year and reopens it once confirmed", async () => {
        useStore.setState({ route: { page: "year", year: 2026 } });

        runPageCommand("year:reopen");

        await waitFor(() => expect(openQuestion()?.title).toBe("Reopen Tax Year 2026?"));
        expect(mocked.yearReopen).not.toHaveBeenCalled();
        answerQuestion(true);
        await vi.waitFor(() => expect(mocked.yearReopen).toHaveBeenCalledWith(2026));
      });

      it("shows an error toast and asks nothing for an open year", async () => {
        useStore.setState({ route: { page: "year", year: 2025 } });

        runPageCommand("year:reopen");

        await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "Tax Year 2025 isn't closed" }]));
        expect(openQuestion()).toBeNull();
        expect(mocked.yearReopen).not.toHaveBeenCalled();
      });
    });

    it("does nothing when there is no tax year", async () => {
      mocked.listTaxYears.mockResolvedValue([]);

      runPageCommand("year:close");

      await vi.waitFor(() => expect(mocked.listTaxYears).toHaveBeenCalled());
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(useStore.getState().yearSheet).toBeNull();
      expect(toasts()).toEqual([]);
    });

    it("reports a failing tax year list as an error toast", async () => {
      mocked.listTaxYears.mockRejectedValue({ kind: "io", message: "Database locked", code: null });

      runPageCommand("year:log");

      await vi.waitFor(() => expect(toasts()).toEqual([{ kind: "error", message: "Database locked" }]));
    });
  });

  it("opens the Add document sheet for the invoice the owner chose for document:add", async () => {
    const preview = addPreview();
    mocked.documentAddChoose.mockResolvedValue(preview);

    runPageCommand("document:add");

    await vi.waitFor(() => expect(useStore.getState().addPreview).toEqual(preview));
  });

  it("opens the Add document sheet on the invoice kind for document:add", async () => {
    const preview = addPreview();
    mocked.documentAddChoose.mockResolvedValue(preview);
    useStore.setState({ addKind: "other" });

    runPageCommand("document:add");

    await vi.waitFor(() => expect(useStore.getState().addPreview).toEqual(preview));
    expect(useStore.getState().addKind).toBe("invoice");
  });

  it.each([
    ["payslip:add", "payslip"],
    ["other:add", "other"],
  ] as const)("opens the Add document sheet on the %s kind for the PDF the owner chose", async (id, kind) => {
    const preview = addPreview();
    mocked.documentAddChoose.mockResolvedValue(preview);

    runPageCommand(id);

    await vi.waitFor(() => expect(useStore.getState().addPreview).toEqual(preview));
    expect(useStore.getState().addKind).toBe(kind);
  });

  it.each(["payslip:add", "other:add"])("opens no sheet for %s when the file dialog is cancelled", async (id) => {
    mocked.documentAddChoose.mockResolvedValue(null);

    runPageCommand(id);

    await vi.waitFor(() => expect(mocked.documentAddChoose).toHaveBeenCalled());
    await Promise.resolve();
    expect(useStore.getState().addPreview).toBeNull();
  });

  describe("view:payslips", () => {
    it.each([
      [false, true],
      [true, false],
    ])("saves the payslip panel as %s to %s", async (current, next) => {
      mocked.getSettings.mockResolvedValue(settings({ payslipPanel: current }));

      runPageCommand("view:payslips");

      await vi.waitFor(() => expect(mocked.updateSettings).toHaveBeenCalledWith({ payslipPanel: next }));
    });

    it("reports a setting that cannot be saved as an error toast", async () => {
      mocked.getSettings.mockResolvedValue(settings());
      mocked.updateSettings.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

      runPageCommand("view:payslips");

      await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Disk full"]));
    });
  });
});

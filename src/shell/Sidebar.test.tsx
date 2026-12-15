import { runPageCommand, setUsageRecorder, type UsageEvent } from "@burrow/ui";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { setLanguage } from "../i18n";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { mountCommandHandlers } from "../test/commandHandlers";
import { renderWithQuery as render } from "../test/renderWithQuery";
import { events } from "../test/apiMock";
import { addPreview } from "../test/documents";
import { settings } from "../test/settings";
import { accountCoverage, coverage } from "../test/statements";
import { Sidebar } from "./Sidebar";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", addPreview: null, documentsTab: "invoices", statementsYear: null });
  mocked.statementsCoverage.mockResolvedValue(coverage());
  mocked.getSettings.mockResolvedValue(settings());
  mountCommandHandlers();
});

describe("Sidebar", () => {
  it("badges Accounts with the lines to review Rust counts", async () => {
    mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 3 }), accountCoverage({ id: "acc-2", toReview: 4 })], toReview: 7 }));

    render(<Sidebar years={[]} />);

    const badge = await screen.findByLabelText("7 to review");
    expect(badge.textContent).toBe("7");
    expect(screen.getByRole("button", { name: /Accounts/ }).contains(badge)).toBe(true);
  });

  it("badges the count of all lines to review, not what the accounts listed add up to", async () => {
    mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 2 })], toReview: 6 }));

    render(<Sidebar years={[]} />);

    expect(await screen.findByLabelText("6 to review")).toBeTruthy();
    expect(screen.queryByLabelText("2 to review")).toBeNull();
  });

  it("counts the lines to review regardless of the header filter", async () => {
    useStore.setState({ filter: "market" });

    render(<Sidebar years={[]} />);

    await screen.findByRole("button", { name: "Accounts" });
    expect(mocked.statementsCoverage).toHaveBeenCalledWith("", undefined);
    expect(mocked.statementsCoverage).not.toHaveBeenCalledWith("market", undefined);
  });

  it("shows no badge when no line waits for review", async () => {
    render(<Sidebar years={[]} />);

    await screen.findByRole("button", { name: "Accounts" });
    expect(screen.queryByLabelText(/to review/)).toBeNull();
  });

  it.each([
    ["Today", { page: "today" }],
    ["Subscriptions", { page: "subscriptions" }],
    ["Accounts", { page: "statements" }],
    ["Documents", { page: "documents", tab: "invoices" }],
  ])("opens the %s page when its row is clicked, as its Go command does", async (name, route) => {
    useStore.setState({ route: { page: "review" } });
    render(<Sidebar years={[]} />);

    await userEvent.click(await screen.findByRole("button", { name }));

    const clicked = useStore.getState().route;
    useStore.setState({ route: { page: "review" } });
    runPageCommand(`go:${route.page}`);
    expect(clicked).toEqual(route);
    expect(useStore.getState().route).toEqual(clicked);
  });

  it.each([
    ["Today", "go:today"],
    ["Subscriptions", "go:subscriptions"],
    ["Accounts", "go:statements"],
    ["Documents", "go:documents"],
  ])("records a click on the %s row as its command run from a button", async (name, id) => {
    const recorded: UsageEvent[] = [];
    setUsageRecorder((event) => void recorded.push(event));
    render(<Sidebar years={[]} />);

    await userEvent.click(await screen.findByRole("button", { name }));

    setUsageRecorder(null);
    expect(recorded).toEqual([{ event: "command", id, via: "button" }]);
  });

  it("opens a tax year when its row is clicked", async () => {
    render(<Sidebar years={[{ year: 2026, closed: false }]} />);

    await userEvent.click(await screen.findByRole("button", { name: /Tax year 2026/ }));

    expect(useStore.getState().route).toEqual({ page: "year", year: 2026 });
  });

  it("marks the row of the page the nested page belongs to as current", async () => {
    useStore.setState({ route: { page: "payslip", payslipId: "ps-1" } });
    render(<Sidebar years={[]} />);

    expect((await screen.findByRole("button", { name: "Documents" })).getAttribute("aria-current")).toBe("page");
    expect(screen.getByRole("button", { name: "Today" }).getAttribute("aria-current")).toBeNull();
  });

  it("starts adding an invoice when Choose File… in the drop zone is clicked", async () => {
    const preview = addPreview();
    mocked.documentAddChoose.mockResolvedValue(preview);
    render(<Sidebar years={[]} />);

    const choose = await screen.findByRole("button", { name: "Choose File…" });
    expect(choose).toBeEnabled();
    await userEvent.click(choose);

    await waitFor(() => expect(useStore.getState().addPreview).toEqual(preview));
  });

  describe("drop zone hover", () => {
    async function dropHoverHandler() {
      await waitFor(() => expect(events.listening("drop_hover")).toBeGreaterThan(0));
      return (over: boolean) => events.emit("drop_hover", over);
    }

    it("asks to drop a PDF while nothing is dragged over the window", async () => {
      render(<Sidebar years={[]} />);

      expect(await screen.findByText("Drop a PDF")).toBeTruthy();
      expect(screen.queryByText("Release to add")).toBeNull();
    });

    it("asks to release once Rust reports a PDF over the window", async () => {
      render(<Sidebar years={[]} />);
      const hover = await dropHoverHandler();

      hover(true);

      expect(screen.getByText("Release to add")).toBeTruthy();
      expect(screen.queryByText("Drop a PDF")).toBeNull();
    });

    it("asks to drop a PDF again once Rust reports the drag left", async () => {
      render(<Sidebar years={[]} />);
      const hover = await dropHoverHandler();

      hover(true);
      hover(false);

      expect(screen.getByText("Drop a PDF")).toBeTruthy();
      expect(screen.queryByText("Release to add")).toBeNull();
    });

    it("stops listening on unmount", async () => {
      const { unmount } = render(<Sidebar years={[]} />);
      await waitFor(() => expect(events.listening("drop_hover")).toBeGreaterThan(0));

      unmount();

      await waitFor(() => expect(events.listening("drop_hover")).toBe(0));
    });
  });

  describe("without transactions", () => {
    it("hides the Subscriptions and Accounts rows and keeps Today and Documents", async () => {
      mocked.getSettings.mockResolvedValue(settings({ transactions: false }));

      render(<Sidebar years={[]} />);

      await waitFor(() => expect(screen.queryByRole("button", { name: "Accounts" })).toBeNull());
      expect(screen.queryByRole("button", { name: "Subscriptions" })).toBeNull();
      expect(screen.getByRole("button", { name: "Today" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Documents" })).toBeTruthy();
    });

    it("shows all rows while transactions are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ transactions: true }));

      render(<Sidebar years={[]} />);

      expect(await screen.findByRole("button", { name: "Accounts" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Subscriptions" })).toBeTruthy();
    });
  });

  describe("in German", () => {
    beforeEach(() => setLanguage("de"));

    it.each(["Heute", "Abos", "Konten", "Dokumente"])("names the %s page in German", async (name) => {
      render(<Sidebar years={[]} />);

      expect(await screen.findByRole("button", { name })).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Accounts" })).toBeNull();
    });

    it("writes the badge, the tax years and the drop zone in German", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 3 })] }));

      render(<Sidebar years={[{ year: 2026, closed: false }]} />);

      expect(await screen.findByLabelText("3 zu prüfen")).toBeTruthy();
      expect(screen.getByRole("button", { name: /Steuerjahr 2026/ })).toBeTruthy();
      expect(screen.getByText("PDF hier ablegen")).toBeTruthy();
      expect(screen.getByText("Kontoauszüge erkennt Hamster; sonst fragt es, was es ist")).toBeTruthy();
      expect(screen.getByRole("button", { name: "Datei auswählen …" })).toBeTruthy();
    });
  });
});

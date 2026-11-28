import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { EMPTY_FILTER } from "../statements/filter/conditions";
import { withMenus } from "../test/popup";
import { renderWithQuery as render } from "../test/renderWithQuery";
import { reviewQueue } from "../test/review";
import { accountLines, lineView, statementGroup } from "../test/statements";
import { AccountPage } from "./AccountPage";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], toasts: [], filter: "", scroll: 0, lineFilter: EMPTY_FILTER });
  mocked.accountLines.mockResolvedValue(accountLines());
  mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));
});

describe("AccountPage", () => {
  it("asks for the lines of the account it shows", async () => {
    render(<AccountPage accountId="acc-7" />);

    await screen.findByRole("region");
    expect(mocked.accountLines).toHaveBeenCalledWith("acc-7", "", EMPTY_FILTER);
  });

  it("asks for the lines matching the header filter", async () => {
    useStore.setState({ filter: "software" });
    render(<AccountPage accountId="acc-7" />);

    await screen.findByRole("region");
    expect(mocked.accountLines).toHaveBeenCalledWith("acc-7", "software", EMPTY_FILTER);
  });

  it("asks for every account's lines when it has no account", async () => {
    render(<AccountPage accountId={null} />);

    await screen.findByRole("region");
    expect(mocked.accountLines).toHaveBeenCalledWith(null, "", EMPTY_FILTER);
  });

  describe("summary line", () => {
    const summary = { count: "3 lines", credits: "+€2,850.00", debits: "−€45.20", total: "+€2,804.80" };

    it("shows the count, incoming, outgoing and total of the filtered lines", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ summary }));
      render(<AccountPage accountId="acc-1" />);

      const line = await screen.findByRole("status");
      expect(line.textContent).toContain("3 lines");
      expect(line.textContent).toContain("In +€2,850.00");
      expect(line.textContent).toContain("Out −€45.20");
      expect(line.textContent).toContain("Total +€2,804.80");
    });

    it.each([
      ["In", { credits: null }],
      ["Out", { debits: null }],
    ] as const)("leaves out %s when it has no amount", async (label, patch) => {
      mocked.accountLines.mockResolvedValue(accountLines({ summary: { ...summary, ...patch } }));
      render(<AccountPage accountId="acc-1" />);

      const line = await screen.findByRole("status");
      expect(line.textContent).not.toContain(`${label} `);
      expect(line.textContent).toContain("Total +€2,804.80");
    });

    it("is absent when the lines have no summary", async () => {
      render(<AccountPage accountId="acc-1" />);

      await screen.findByRole("region");
      expect(screen.queryByRole("status")).toBeNull();
    });
  });

  describe("while the lines are narrowed", () => {
    beforeEach(() => {
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [] }));
    });

    it("says nothing matches when the line filter leaves no line", async () => {
      useStore.setState({ lineFilter: { open: true, conditions: [] } });
      render(<AccountPage accountId="acc-1" />);

      expect(await screen.findByText("No matching lines")).toBeTruthy();
      expect(screen.getByText("Nothing matches the filter.")).toBeTruthy();
      expect(screen.queryByText("No lines")).toBeNull();
    });

    it("says nothing matches when a condition leaves no line", async () => {
      useStore.setState({ lineFilter: { open: false, conditions: [{ field: "amount", op: "above", value: "999999" }] } });
      render(<AccountPage accountId="acc-1" />);

      expect(await screen.findByText("No matching lines")).toBeTruthy();
    });

    it("says nothing matches when the header filter leaves no line", async () => {
      useStore.setState({ filter: "zzz" });
      render(<AccountPage accountId="acc-1" />);

      expect(await screen.findByText("No matching lines")).toBeTruthy();
    });
  });

  it("shows each statement with its label, range and line count", async () => {
    mocked.accountLines.mockResolvedValue(
      accountLines({
        groups: [
          statementGroup({ id: "st-2", label: "Nr. 010/2026", range: "1 Nov – 10 Nov", count: "1 line" }),
          statementGroup({ id: "st-1", label: "Nr. 009/2026", range: "1 Oct – 31 Oct", count: "62 lines", lines: [lineView({ id: "line-9", title: "Example Cinema" })] }),
        ],
      }),
    );

    render(<AccountPage accountId="acc-1" />);

    const newest = await screen.findByRole("region", { name: "Nr. 010/2026" });
    expect(within(newest).getByText("1 Nov – 10 Nov")).toBeTruthy();
    expect(within(newest).getByText("1 line")).toBeTruthy();
    expect(within(newest).getByText("Example Market")).toBeTruthy();
    const older = screen.getByRole("region", { name: "Nr. 009/2026" });
    expect(within(older).getByText("62 lines")).toBeTruthy();
    expect(within(older).getByText("Example Cinema")).toBeTruthy();
    expect(screen.getAllByRole("region").map((r) => r.getAttribute("aria-label"))).toEqual(["Nr. 010/2026", "Nr. 009/2026"]);
  });

  it("notes a gap before a statement after its lines", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ missingBefore: "No statement for 11–31 Oct" })] }));

    render(<AccountPage accountId="acc-1" />);

    const group = await screen.findByRole("region", { name: "Nr. 010/2026" });
    expect(within(group).getByRole("note").textContent).toBe("No statement for 11–31 Oct");
  });

  it("opens the statement's page when its label is clicked", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ id: "st-2", label: "Nr. 010/2026" }), statementGroup({ id: "st-1", label: "Nr. 009/2026" })] }));
    render(<AccountPage accountId="acc-1" />);

    await userEvent.click(await screen.findByRole("button", { name: "Nr. 009/2026" }));

    expect(useStore.getState().route).toEqual({ page: "statement", statementId: "st-1" });
  });

  describe("opened from a statement", () => {
    let scrolled: Element[];

    beforeEach(() => {
      scrolled = [];
      Element.prototype.scrollIntoView = function (this: Element) {
        scrolled.push(this);
      };
    });

    afterEach(() => {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    });

    it("scrolls that statement's lines into view once they are shown", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ id: "st-2", label: "Nr. 010/2026" }), statementGroup({ id: "st-1", label: "Nr. 009/2026" })] }));

      render(<AccountPage accountId="acc-1" statementId="st-1" />);

      const older = await screen.findByRole("region", { name: "Nr. 009/2026" });
      await waitFor(() => expect(scrolled).toEqual([older]));
    });

    it("scrolls nowhere on a return visit, which keeps where the page was left", async () => {
      useStore.setState({ scroll: 320 });
      render(<AccountPage accountId="acc-1" statementId="st-1" />);

      await screen.findByRole("region", { name: "Nr. 010/2026" });
      expect(scrolled).toEqual([]);
    });

    it("scrolls nowhere when no statement was asked for", async () => {
      render(<AccountPage accountId="acc-1" />);

      await screen.findByRole("region", { name: "Nr. 010/2026" });
      expect(scrolled).toEqual([]);
    });

    it("scrolls nowhere when the statement is not among the lines", async () => {
      render(<AccountPage accountId="acc-1" statementId="st-gone" />);

      await screen.findByRole("region", { name: "Nr. 010/2026" });
      expect(scrolled).toEqual([]);
    });
  });

  describe("opened for one line", () => {
    let scrolled: { element: Element; options: ScrollIntoViewOptions | undefined }[];

    beforeEach(() => {
      scrolled = [];
      Element.prototype.scrollIntoView = function (this: Element, options?: boolean | ScrollIntoViewOptions) {
        scrolled.push({ element: this, options: options as ScrollIntoViewOptions | undefined });
      };
      mocked.accountLines.mockResolvedValue(
        accountLines({ groups: [statementGroup({ lines: [lineView({ id: "line-1", title: "Example Market", status: "anv", action: "anv", itemKey: "kz-169" }), lineView({ id: "line-2", title: "Example Cinema" })] })] }),
      );
    });

    afterEach(() => {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    });

    it("scrolls that line to the middle and flashes it", async () => {
      render(<AccountPage accountId="acc-1" lineId="line-2" />);

      const row = await screen.findByRole("button", { name: "Change Example Cinema" });
      await waitFor(() => expect(scrolled).toEqual([{ element: row, options: { block: "center" } }]));
      expect(row.classList.contains("flash")).toBe(true);
      expect(screen.getByRole("button", { name: "Change Example Market" }).classList.contains("flash")).toBe(false);
    });

    it("stops flashing when the animation ends", async () => {
      render(<AccountPage accountId="acc-1" lineId="line-2" />);
      const row = await screen.findByRole("button", { name: "Change Example Cinema" });
      await waitFor(() => expect(row.classList.contains("flash")).toBe(true));

      fireEvent.animationEnd(row);

      expect(row.classList.contains("flash")).toBe(false);
    });

    it("opens the change sheet for that line when asked to edit it", async () => {
      render(withMenus(<AccountPage accountId="acc-1" lineId="line-1" edit />));

      const dialog = await screen.findByRole("dialog", { name: "What is this line?" });
      expect(within(dialog).getByText("Example Market")).toBeTruthy();
      expect(within(dialog).getByText("−€22.48")).toBeTruthy();
    });

    it("opens no sheet when it only shows the line", async () => {
      render(withMenus(<AccountPage accountId="acc-1" lineId="line-1" edit={false} />));

      await waitFor(() => expect(scrolled).toHaveLength(1));
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("flashes and scrolls nothing when no line was asked for", async () => {
      render(<AccountPage accountId="acc-1" />);

      const row = await screen.findByRole("button", { name: "Change Example Cinema" });
      expect(scrolled).toEqual([]);
      expect(row.classList.contains("flash")).toBe(false);
    });

    it("flashes and scrolls nothing when the line is not among the lines", async () => {
      render(<AccountPage accountId="acc-1" lineId="line-gone" edit />);

      await screen.findByRole("button", { name: "Change Example Cinema" });
      expect(scrolled).toEqual([]);
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  it("shows no note when nothing is missing before a statement", async () => {
    render(<AccountPage accountId="acc-1" />);

    await screen.findByRole("region", { name: "Nr. 010/2026" });
    expect(screen.queryByRole("note")).toBeNull();
  });

  it("shows a line's date, title and amount", async () => {
    render(<AccountPage accountId="acc-1" />);

    const group = await screen.findByRole("region", { name: "Nr. 010/2026" });
    expect(within(group).getByText("10 Nov")).toBeTruthy();
    expect(within(group).getByText("Example Market")).toBeTruthy();
    expect(within(group).getByText("−€22.48")).toBeTruthy();
    expect(within(group).queryByText("Transfer")).toBeNull();
  });

  it("shows the original amount of a card payment in a foreign currency", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ title: "Example Software", original: "USD 24.00", amount: "−€22.10" })] })] }));

    render(<AccountPage accountId="acc-1" />);

    expect(await screen.findByText("USD 24.00")).toBeTruthy();
    expect(screen.getByText("−€22.10")).toBeTruthy();
  });

  it("marks a transfer between own accounts", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ title: "To Savings", transfer: true })] })] }));

    render(<AccountPage accountId="acc-1" />);

    expect(await screen.findByText("Transfer")).toBeTruthy();
  });

  it.each([
    ["anv", "ANV", "KZ 720"],
    ["subscription", "Subscription", "Matched by rule"],
  ] as const)("marks a %s line with its chip and note", async (status, chip, note) => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ status, note })] })] }));

    render(<AccountPage accountId="acc-1" />);

    expect(await screen.findByText(chip)).toBeTruthy();
    expect(screen.getByText(note)).toBeTruthy();
  });

  it.each([
    ["ignored", "Ignored by rule"],
    ["review", "Waiting for review"],
  ] as const)("shows the note of a %s line without a chip", async (status, note) => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ status, note })] })] }));

    render(<AccountPage accountId="acc-1" />);

    expect(await screen.findByText(note)).toBeTruthy();
    expect(screen.queryByText("ANV")).toBeNull();
    expect(screen.queryByText("Subscription")).toBeNull();
  });

  it("shows no note for a line without one", async () => {
    render(<AccountPage accountId="acc-1" />);

    const group = await screen.findByRole("region", { name: "Nr. 010/2026" });
    expect(within(group).queryByText(/KZ|rule|review/)).toBeNull();
  });

  describe("a line paid for a document", () => {
    it("shows a paperclip titled with the document's title", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ documents: [{ id: "doc-1", title: "Demo Desk Lamp" }] })] })] }));

      render(<AccountPage accountId="acc-1" />);

      expect(await screen.findByTitle("Paid document: Demo Desk Lamp")).toBeTruthy();
    });

    it("lists every linked title in the tooltip", async () => {
      mocked.accountLines.mockResolvedValue(
        accountLines({ groups: [statementGroup({ lines: [lineView({ documents: [{ id: "doc-1", title: "Demo Desk Lamp" }, { id: "doc-2", title: "Demo Monitor Stand" }] })] })] }),
      );

      render(<AccountPage accountId="acc-1" />);

      expect(await screen.findByTitle("Paid document: Demo Desk Lamp, Demo Monitor Stand")).toBeTruthy();
    });

    it("shows no paperclip on a line without documents", async () => {
      render(<AccountPage accountId="acc-1" />);

      await screen.findByRole("region", { name: "Nr. 010/2026" });
      expect(screen.queryByTitle(/Paid document/)).toBeNull();
    });
  });

  it("shows a credit with its plus sign", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ title: "Example Employer", amount: "+€2,850.00", credit: true })] })] }));

    render(<AccountPage accountId="acc-1" />);

    expect(await screen.findByText("+€2,850.00")).toBeTruthy();
  });

  it("says so when the account has no imported statement", async () => {
    mocked.accountLines.mockResolvedValue(accountLines({ groups: [] }));

    render(<AccountPage accountId="acc-1" />);

    expect(await screen.findByText("No lines")).toBeTruthy();
    expect(screen.getByText("This account has no imported statement yet.")).toBeTruthy();
  });

  describe("changing a line", () => {
    const withLine = (patch: Parameters<typeof lineView>[0]) => mocked.accountLines.mockResolvedValue(accountLines({ groups: [statementGroup({ lines: [lineView({ title: "Example Market", ...patch })] })] }));

    it("names each line row after its title", async () => {
      render(<AccountPage accountId="acc-1" />);

      expect(await screen.findByRole("button", { name: "Change Example Market" })).toBeTruthy();
    });

    it.each([
      ["anv", "anv"],
      ["subscription", "subscription"],
      ["ignored", "ignore"],
    ] as const)("opens the sheet for a %s line", async (status, action) => {
      withLine({ status, action, itemKey: "kz-169" });
      render(withMenus(<AccountPage accountId="acc-1" />));

      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      const dialog = await screen.findByRole("dialog", { name: "What is this line?" });
      expect(within(dialog).getByText("Example Market")).toBeTruthy();
      expect(within(dialog).getByText("−€22.48")).toBeTruthy();
    });

    it("opens the review for a line waiting for a decision, without a sheet", async () => {
      withLine({ status: "review", note: "Waiting for review" });
      render(<AccountPage accountId="acc-1" />);

      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1", accountId: "acc-1" });
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("opens the review without an account from the all-accounts page", async () => {
      withLine({ status: "review", note: "Waiting for review" });
      render(<AccountPage accountId={null} />);

      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1" });
    });

    it("carries the header filter text into the review as a batch", async () => {
      withLine({ status: "review", note: "Waiting for review" });
      useStore.setState({ filter: "market" });
      render(<AccountPage accountId="acc-1" />);

      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1", accountId: "acc-1", batch: { query: "market", lineFilter: EMPTY_FILTER } });
    });

    it("carries a line filter into the review as a batch", async () => {
      const lineFilter = { open: false, conditions: [{ field: "amount", op: "above", value: "10" }] } as const;
      withLine({ status: "review", note: "Waiting for review" });
      useStore.setState({ lineFilter: { open: false, conditions: [...lineFilter.conditions] } });
      render(<AccountPage accountId="acc-1" />);

      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1", accountId: "acc-1", batch: { query: "", lineFilter } });
    });

    it("opens the review without a batch when nothing narrows the lines", async () => {
      withLine({ status: "review", note: "Waiting for review" });
      render(<AccountPage accountId="acc-1" />);

      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      expect(useStore.getState().route).not.toHaveProperty("batch", expect.anything());
    });

    it("disables the row of a transfer", async () => {
      withLine({ status: "transfer", transfer: true });
      render(<AccountPage accountId="acc-1" />);

      const row = await screen.findByRole<HTMLButtonElement>("button", { name: "Change Example Market" });
      expect(row.disabled).toBe(true);
    });

    it("closes the sheet with Cancel", async () => {
      withLine({ status: "ignored" });
      render(withMenus(<AccountPage accountId="acc-1" />));
      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));

      await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("dialog")).toBeNull();
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
    });

    it("closes the sheet after a saved change", async () => {
      withLine({ status: "anv", action: "anv", itemKey: "kz-169" });
      mocked.reviewDecide.mockResolvedValue("Ignore: Example Market");
      render(withMenus(<AccountPage accountId="acc-1" />));
      await userEvent.click(await screen.findByRole("button", { name: "Change Example Market" }));
      await userEvent.click(await screen.findByRole("button", { name: "Ignore" }));

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    });
  });

  it("says the account is gone and shows the error when it cannot be read", async () => {
    mocked.accountLines.mockRejectedValue({ kind: "not_found", message: "No such account", code: null });

    render(<AccountPage accountId="gone" />);

    expect(await screen.findByText("No such account")).toBeTruthy();
    expect(screen.getByText("It may have been removed.")).toBeTruthy();
  });
});

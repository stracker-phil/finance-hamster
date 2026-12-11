import { screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { renderWithQuery as render } from "../test/renderWithQuery";
import { accountCoverage, coverage } from "../test/statements";
import { StatementsPage } from "./StatementsPage";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", importPreview: null, statementsYear: null });
  mocked.statementsCoverage.mockResolvedValue(coverage());
  mocked.settingsShow.mockResolvedValue(undefined);
});

describe("StatementsPage", () => {
  it("shows each account with its last statement and state", async () => {
    render(<StatementsPage />);

    expect(await screen.findByText("Private")).toBeTruthy();
    expect(screen.getByText("Nr. 010 · until 10 Nov")).toBeTruthy();
    expect(screen.getByText("Up to date")).toBeTruthy();
  });

  it("asks for the accounts matching the header filter", async () => {
    useStore.setState({ filter: "sav" });

    render(<StatementsPage />);

    await screen.findByText("Private");
    expect(mocked.statementsCoverage).toHaveBeenCalledWith("sav", undefined);
  });

  it("asks for the year of its route", async () => {
    render(<StatementsPage year={2025} />);

    await screen.findByText("Private");
    expect(mocked.statementsCoverage).toHaveBeenCalledWith("", 2025);
  });

  it("asks for the year chosen last when its route names none", async () => {
    useStore.setState({ statementsYear: 2025 });

    render(<StatementsPage />);

    await screen.findByText("Private");
    expect(mocked.statementsCoverage).toHaveBeenCalledWith("", 2025);
  });

  it("prefers the year of its route over the one chosen last", async () => {
    useStore.setState({ statementsYear: 2025 });

    render(<StatementsPage year={2024} />);

    await screen.findByText("Private");
    expect(mocked.statementsCoverage).toHaveBeenCalledWith("", 2024);
    expect(mocked.statementsCoverage).not.toHaveBeenCalledWith("", 2025);
  });

  it("shows the month heads", async () => {
    render(<StatementsPage />);

    await screen.findByText("Private");
    for (const label of ["Jan", "Jun", "Nov", "Dec"]) expect(screen.getByText(label)).toBeTruthy();
  });

  it("offers the coverage note as the legend's tooltip instead of page text", async () => {
    const note = "Checked by printed balances · statements must follow each other";
    render(<StatementsPage />);

    await screen.findByText("Private");

    expect(screen.queryByText(note)).toBeNull();
    expect(screen.getByTitle(note)).toBeTruthy();
    expect(screen.getByTitle(note).textContent).toContain("Waiting for Review");
  });

  describe("day grid", () => {
    it.each([
      ["31 Oct: no lines", ["day--done", "day--l0"]],
      ["1 Nov: 3 lines", ["day--done", "day--l2"]],
      ["2 Nov: 2 lines to review", ["day--waiting"]],
      ["3 Nov: no statement", ["day--missing"]],
      ["10 Nov: not imported yet", ["day--pending"]],
      ["11 Nov: not yet", ["day--later"]],
    ])("shows the day titled %j with the classes of its state", async (tip, classes) => {
      render(<StatementsPage />);

      const cell = await screen.findByTitle(tip);

      for (const name of classes) expect(cell.classList.contains(name)).toBe(true);
    });

    it("gives a done day only the level class of its own level", async () => {
      render(<StatementsPage />);

      const cell = await screen.findByTitle("1 Nov: 3 lines");

      expect(cell.className).not.toMatch(/day--l[013]/);
      expect(screen.getByTitle("2 Nov: 2 lines to review").className).not.toMatch(/day--l\d/);
    });

    it("marks today's day and no other", async () => {
      render(<StatementsPage />);

      expect((await screen.findByTitle("10 Nov: not imported yet")).classList.contains("day--today")).toBe(true);
      expect(screen.getByTitle("11 Nov: not yet").classList.contains("day--today")).toBe(false);
      expect(screen.getByTitle("3 Nov: no statement").classList.contains("day--today")).toBe(false);
    });

    it("leaves a day outside the account's span without a title", async () => {
      render(<StatementsPage />);

      await screen.findByText("Private");

      expect(document.querySelectorAll(".day--outside:not([aria-hidden]):not([title])")).toHaveLength(1);
    });

    it("keeps the empty slots before January 1 hidden from assistive technology", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ lead: 5 }));
      render(<StatementsPage />);

      await screen.findByText("Private");

      expect(document.querySelectorAll(".day--outside[aria-hidden='true']")).toHaveLength(5);
    });

    describe("month highlight", () => {
      beforeEach(() => {
        mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage(), accountCoverage({ id: "acc-2", name: "Savings" })] }));
      });

      it("fades the days of other months in every account row while a month label is hovered", async () => {
        render(<StatementsPage />);
        await screen.findByText("Savings");

        await userEvent.hover(screen.getByText("Nov"));

        const october = screen.getAllByTitle("31 Oct: no lines");
        const november = screen.getAllByTitle("1 Nov: 3 lines");
        expect(october).toHaveLength(2);
        for (const cell of october) expect(cell.classList.contains("day--dim")).toBe(true);
        for (const cell of november) expect(cell.classList.contains("day--dim")).toBe(false);
      });

      it("clears the fade when the pointer leaves the label", async () => {
        render(<StatementsPage />);
        await screen.findByText("Savings");
        await userEvent.hover(screen.getByText("Nov"));

        await userEvent.unhover(screen.getByText("Nov"));

        for (const cell of screen.getAllByTitle("31 Oct: no lines")) expect(cell.classList.contains("day--dim")).toBe(false);
      });

      it("fades the other months while a day is hovered", async () => {
        render(<StatementsPage />);
        await screen.findByText("Savings");

        await userEvent.hover(screen.getAllByTitle("1 Nov: 3 lines")[0]);

        for (const cell of screen.getAllByTitle("31 Oct: no lines")) expect(cell.classList.contains("day--dim")).toBe(true);
        expect(screen.getAllByTitle("2 Nov: 2 lines to review")[0].classList.contains("day--dim")).toBe(false);
      });
    });

    describe("clicking a day", () => {
      it.each([
        ["1 Nov: 3 lines", "2026-11-01"],
        ["2 Nov: 2 lines to review", "2026-11-02"],
      ])("filters the account's lines to the day titled %j and opens them", async (tip, date) => {
        mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ id: "acc-9" })] }));
        render(<StatementsPage />);

        await userEvent.click(await screen.findByTitle(tip));

        expect(useStore.getState().lineFilter).toEqual({ open: false, conditions: [{ field: "date", op: "on", value: date }] });
        expect(useStore.getState().route).toEqual({ page: "account", accountId: "acc-9" });
      });

      it.each(["31 Oct: no lines", "3 Nov: no statement", "10 Nov: not imported yet", "11 Nov: not yet"])("does nothing for the day titled %j", async (tip) => {
        const before = useStore.getState().lineFilter;
        render(<StatementsPage />);

        await userEvent.click(await screen.findByTitle(tip));

        expect(useStore.getState().route).toEqual(HOME);
        expect(useStore.getState().lineFilter).toBe(before);
      });
    });
  });

  it("draws each account's tile with the letter and tone Rust picked", async () => {
    mocked.statementsCoverage.mockResolvedValue(
      coverage({ accounts: [accountCoverage({ name: "Private", letter: "P", tone: 0 }), accountCoverage({ id: "acc-2", name: "Savings", letter: "S", tone: 7 })] }),
    );

    render(<StatementsPage />);

    expect((await screen.findByText("P")).className).toContain("acct-0");
    expect(screen.getByText("S").className).toContain("acct-7");
  });

  it("shows how far behind an account is and the note about a gap in its chain", async () => {
    mocked.statementsCoverage.mockResolvedValue(
      coverage({ accounts: [accountCoverage({ name: "Savings", state: "behind", stateLabel: "13 days behind", note: "Nr. 008 is missing between Nr. 007 and Nr. 009" })] }),
    );

    render(<StatementsPage />);

    expect(await screen.findByText("13 days behind")).toBeTruthy();
    expect(screen.getByText("Nr. 008 is missing between Nr. 007 and Nr. 009")).toBeTruthy();
  });

  it.each([
    ["behind", "13 days behind"],
    ["gap", "Gap before Nr. 009"],
  ] as const)("warns with the chip of an account in state %s", async (state, stateLabel) => {
    mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ state, stateLabel })] }));

    render(<StatementsPage />);

    expect((await screen.findByText(stateLabel)).className).toContain("state-chip--warn");
  });

  it("shows no note for an account without a gap", async () => {
    render(<StatementsPage />);

    await screen.findByText("Private");
    expect(screen.queryByText(/is missing/)).toBeNull();
  });

  it("lists several accounts in order", async () => {
    mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage(), accountCoverage({ id: "acc-2", name: "Savings", last: "Nr. 004 · until 30 Sep" })] }));

    render(<StatementsPage />);

    await screen.findByText("Savings");
    const opens = screen.getAllByRole("button", { name: /^Open / }).map((b) => b.getAttribute("aria-label"));
    expect(opens).toEqual(["Open Private", "Open Savings"]);
  });

  it("opens an account's lines when its row is clicked", async () => {
    render(<StatementsPage />);

    await userEvent.click(await screen.findByRole("button", { name: "Open Private" }));

    expect(useStore.getState().route).toEqual({ page: "account", accountId: "acc-1" });
  });

  describe("All transactions link", () => {
    it("opens the lines of every account when there are several accounts", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage(), accountCoverage({ id: "acc-2", name: "Savings" })] }));
      render(<StatementsPage />);

      await userEvent.click(await screen.findByRole("button", { name: "All transactions" }));

      expect(useStore.getState().route).toEqual({ page: "account", accountId: null });
    });

    it("is not offered with a single account", async () => {
      render(<StatementsPage />);

      await screen.findByText("Private");
      expect(screen.queryByRole("button", { name: "All transactions" })).toBeNull();
    });
  });

  it("shows no import header with a drop hint or an Import… button", async () => {
    render(<StatementsPage />);

    await screen.findByText("Private");
    expect(screen.queryByRole("button", { name: "Import…" })).toBeNull();
    expect(screen.queryByText(/Drop a statement PDF/)).toBeNull();
  });

  it("explains the legend of the day cells", async () => {
    render(<StatementsPage />);

    expect(await screen.findByText(/Done, fewer/)).toBeTruthy();
    for (const label of ["Waiting for Review", "No statement", "Not imported yet"]) expect(screen.getByText(label)).toBeTruthy();
  });

  describe("review", () => {
    it("shows the state chip of an account whose lines wait for review", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ state: "review", stateLabel: "3 to review", toReview: 3 })] }));

      render(<StatementsPage />);

      expect(await screen.findByText("3 to review")).toBeTruthy();
    });

    it("counts every line waiting in Review, even those of accounts the filter hides", async () => {
      useStore.setState({ filter: "priv" });
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 2 })], toReview: 5 }));

      render(<StatementsPage />);

      expect(await screen.findByText("5 lines wait for your decision.")).toBeTruthy();
      expect(screen.queryByText("2 lines wait for your decision.")).toBeNull();
    });

    it("shows the same count as the one Rust sends, whatever the accounts add up to", async () => {
      mocked.statementsCoverage.mockResolvedValue(
        coverage({ accounts: [accountCoverage({ toReview: 3 }), accountCoverage({ id: "acc-2", name: "Savings", toReview: 2 })], toReview: 9 }),
      );

      render(<StatementsPage />);

      expect(await screen.findByText("9 lines wait for your decision.")).toBeTruthy();
    });

    it("says a single line waits in the singular", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 1 })] }));

      render(<StatementsPage />);

      expect(await screen.findByText("1 line waits for your decision.")).toBeTruthy();
    });

    it("shows no banner when Rust counts nothing to review", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 0 })], toReview: 0 }));

      render(<StatementsPage />);

      await screen.findByText("Private");
      expect(screen.queryByText(/for your decision/)).toBeNull();
    });

    it("opens the review when Start Review is clicked", async () => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ toReview: 3 })] }));
      render(<StatementsPage />);

      await userEvent.click(await screen.findByRole("button", { name: "Start Review" }));

      expect(useStore.getState().route).toEqual({ page: "review" });
    });

    it("shows no banner when no line waits", async () => {
      render(<StatementsPage />);

      await screen.findByText("Private");
      expect(screen.queryByRole("button", { name: "Start Review" })).toBeNull();
      expect(screen.queryByText(/for your decision/)).toBeNull();
    });
  });

  describe("without an account", () => {
    beforeEach(() => {
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [] }));
    });

    it("asks for the bank account whose statements are imported", async () => {
      render(<StatementsPage />);

      expect(await screen.findByText("No accounts")).toBeTruthy();
      expect(screen.getByText("Add the bank account whose statements you import.")).toBeTruthy();
    });

    it("opens the Accounts settings with Open Accounts…", async () => {
      render(<StatementsPage />);

      await userEvent.click(await screen.findByRole("button", { name: "Open Accounts…" }));

      expect(mocked.settingsShow).toHaveBeenCalledWith("accounts");
    });

    it("shows the error when the settings cannot be opened", async () => {
      mocked.settingsShow.mockRejectedValue({ kind: "io", message: "No window", code: null });
      render(<StatementsPage />);

      await userEvent.click(await screen.findByRole("button", { name: "Open Accounts…" }));

      await waitFor(() => expect(shownToasts().at(-1)).toMatchObject({ kind: "error", message: "No window" }));
    });
  });
});

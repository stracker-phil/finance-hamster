import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { renderWithQuery as render } from "../test/renderWithQuery";
import { accountCoverage, coverage, importPreview } from "../test/statements";
import { StatementsPage } from "./StatementsPage";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", toasts: [], importPreview: null, statementsYear: null });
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

  it("marks the months after today as later", async () => {
    mocked.statementsCoverage.mockResolvedValue(
      coverage({ accounts: [accountCoverage({ months: [{ cover: "full", tip: "Nov: complete" }, { cover: "later", tip: "Dec: not yet" }] })] }),
    );

    render(<StatementsPage />);

    expect((await screen.findByTitle("Dec: not yet")).className).toContain("cov--later");
    expect(screen.getByTitle("Nov: complete").className).not.toContain("cov--later");
  });

  it("shows the month heads and each month's tip", async () => {
    render(<StatementsPage />);

    await screen.findByText("Private");
    for (const label of ["Sep", "Oct", "Nov"]) expect(screen.getByText(label)).toBeTruthy();
    for (const tip of ["Sep: complete", "Oct: until 20 Oct", "Nov: no statement"]) expect(screen.getByTitle(tip)).toBeTruthy();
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

  it("asks for a statement when Import… is clicked", async () => {
    const preview = importPreview();
    mocked.statementImportChoose.mockResolvedValue(preview);
    render(<StatementsPage />);

    await userEvent.click(await screen.findByRole("button", { name: "Import…" }));

    await waitFor(() => expect(useStore.getState().importPreview).toEqual(preview));
  });

  it("explains the legend of the month cells", async () => {
    render(<StatementsPage />);

    for (const label of ["Imported", "Partly", "Missing"]) expect(await screen.findByText(label)).toBeTruthy();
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

      await waitFor(() => expect(useStore.getState().toasts.at(-1)).toMatchObject({ kind: "error", message: "No window" }));
    });
  });
});

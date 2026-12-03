import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { account } from "../../test/accounts";
import { renderWithQuery } from "../../test/renderWithQuery";
import { settings } from "../../test/settings";
import { accountCoverage, coverage } from "../../test/statements";
import { AccountsPage } from "./AccountsPage";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  mocked.listAccounts.mockResolvedValue([account()]);
  mocked.statementsCoverage.mockResolvedValue(coverage({ years: [2026], months: [], accounts: [] }));
  mocked.getSettings.mockResolvedValue(settings({ hideOwnTransfers: true }));
  mocked.updateSettings.mockResolvedValue(settings());
});

describe("AccountsPage", () => {
  describe("account list", () => {
    it("lists each account with its bank and masked IBAN", async () => {
      mocked.listAccounts.mockResolvedValue([account(), account({ id: "acc-2", name: "Savings", bank: "Sample Bank", ibanMasked: "AT•• •••• 0002" })]);
      renderWithQuery(<AccountsPage />);

      expect(await screen.findByText("Private")).toBeTruthy();
      expect(screen.getByText(/^Example Bank · AT•• •••• 0001/)).toBeTruthy();
      expect(screen.getByText("Savings")).toBeTruthy();
      expect(screen.getByText(/^Sample Bank · AT•• •••• 0002/)).toBeTruthy();
    });

    it("leaves out the bank separator when the bank is empty", async () => {
      mocked.listAccounts.mockResolvedValue([account({ bank: "" })]);
      renderWithQuery(<AccountsPage />);

      expect(await screen.findByText(/^AT•• •••• 0001 · /)).toBeTruthy();
    });

    it("adds the last statement of each account", async () => {
      mocked.listAccounts.mockResolvedValue([account(), account({ id: "acc-2", name: "Savings", bank: "Sample Bank", ibanMasked: "AT•• •••• 0002" })]);
      mocked.statementsCoverage.mockResolvedValue(coverage({ accounts: [accountCoverage({ id: "acc-1", last: "Nr. 010 · until 10 Nov" })] }));
      renderWithQuery(<AccountsPage />);

      expect(await screen.findByText("Example Bank · AT•• •••• 0001 · Nr. 010 · until 10 Nov")).toBeTruthy();
      expect(screen.getByText("Sample Bank · AT•• •••• 0002 · no statement yet")).toBeTruthy();
    });

    it("says no statement yet for an account while the coverage is unknown", async () => {
      renderWithQuery(<AccountsPage />);

      expect(await screen.findByText("Example Bank · AT•• •••• 0001 · no statement yet")).toBeTruthy();
    });

    it("says there are no accounts yet when the list is empty", async () => {
      mocked.listAccounts.mockResolvedValue([]);
      renderWithQuery(<AccountsPage />);

      expect(await screen.findByText("No accounts yet")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Edit…" })).toBeNull();
    });
  });

  describe("sheets", () => {
    it("opens the edit sheet of the account whose Edit… is clicked", async () => {
      mocked.listAccounts.mockResolvedValue([account(), account({ id: "acc-2", name: "Savings" })]);
      renderWithQuery(<AccountsPage />);
      await screen.findByText("Savings");

      await userEvent.click(screen.getAllByRole("button", { name: "Edit…" })[1]);

      expect(screen.getByRole("dialog", { name: "Edit Account" })).toBeTruthy();
      expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe("Savings");
    });

    it("opens an empty add sheet from Add Account…", async () => {
      renderWithQuery(<AccountsPage />);

      await userEvent.click(screen.getByRole("button", { name: "Add Account…" }));

      expect(screen.getByRole("dialog", { name: "Add Account" })).toBeTruthy();
      expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe("");
    });

    it("closes the sheet on Cancel", async () => {
      renderWithQuery(<AccountsPage />);
      await userEvent.click(screen.getByRole("button", { name: "Add Account…" }));

      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  describe("transactions switch", () => {
    const toggle = () => screen.getByRole("switch", { name: "Bank statements and subscriptions" });

    it("is on and locked with the reason while the profile has bank accounts", async () => {
      renderWithQuery(<AccountsPage />);

      await screen.findByText("Private");
      expect(toggle()).toBeChecked();
      expect(toggle()).toBeDisabled();
      expect(screen.getByText("A profile with bank accounts keeps its statements.")).toBeTruthy();
    });

    it("turns transactions off without accounts and saves it", async () => {
      mocked.listAccounts.mockResolvedValue([]);
      renderWithQuery(<AccountsPage />);
      await screen.findByText("No accounts yet");
      expect(toggle()).toBeEnabled();

      await userEvent.click(toggle());

      expect(mocked.updateSettings).toHaveBeenCalledWith({ transactions: false });
    });

    it("turns transactions back on and saves it", async () => {
      mocked.listAccounts.mockResolvedValue([]);
      mocked.getSettings.mockResolvedValue(settings({ transactions: false }));
      renderWithQuery(<AccountsPage />);
      await waitFor(() => expect(toggle()).not.toBeChecked());

      await userEvent.click(toggle());

      expect(mocked.updateSettings).toHaveBeenCalledWith({ transactions: true });
    });

    it("shows only the transactions group while transactions are off", async () => {
      mocked.listAccounts.mockResolvedValue([]);
      mocked.getSettings.mockResolvedValue(settings({ transactions: false }));
      renderWithQuery(<AccountsPage />);

      await waitFor(() => expect(toggle()).not.toBeChecked());
      expect(screen.getByText("Off, this profile keeps only documents and tax years.")).toBeTruthy();
      expect(screen.queryByText("No accounts yet")).toBeNull();
      expect(screen.queryByRole("switch", { name: "Hide transfers between my accounts" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Add Account…" })).toBeNull();
    });
  });

  describe("hide transfers switch", () => {
    const toggle = () => screen.getByRole("switch", { name: "Hide transfers between my accounts" });

    it("shows the saved value", async () => {
      mocked.getSettings.mockResolvedValue(settings({ hideOwnTransfers: false }));
      renderWithQuery(<AccountsPage />);

      await waitFor(() => expect(toggle()).not.toBeChecked());
    });

    it("saves turning it off", async () => {
      renderWithQuery(<AccountsPage />);
      await waitFor(() => expect(toggle()).toBeChecked());

      await userEvent.click(toggle());

      expect(mocked.updateSettings).toHaveBeenCalledWith({ hideOwnTransfers: false });
    });
  });
});

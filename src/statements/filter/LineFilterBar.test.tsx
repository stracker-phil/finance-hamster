import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { AccountPage } from "../../pages/AccountPage";
import { HOME } from "../../state/route";
import { useStore } from "../../state/store";
import { account } from "../../test/accounts";
import { choose, popUpOptions, withMenus } from "../../test/popup";
import { renderWithQuery as render } from "../../test/renderWithQuery";
import { reviewQueue } from "../../test/review";
import { accountLines } from "../../test/statements";
import { EMPTY_FILTER } from "./conditions";
import { LineFilterBar } from "./LineFilterBar";

const mocked = vi.mocked(api, true);

const renderList = (accountId: string | null) =>
  render(
    withMenus(
      <>
        <LineFilterBar accountId={accountId} />
        <AccountPage accountId={accountId} />
      </>,
    ),
  );

const openFilter = async () => {
  await userEvent.click(screen.getByRole("button", { name: /^Filter/ }));
  return screen.findByRole("dialog", { name: "Show lines where" });
};

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: HOME, back: [], forward: [], toasts: [], filter: "", scroll: 0, menu: null, lineFilter: EMPTY_FILTER });
  mocked.accountLines.mockResolvedValue(accountLines());
  mocked.listAccounts.mockResolvedValue([account(), account({ id: "acc-2", name: "Savings" })]);
  mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));
});

describe("LineFilterBar", () => {
  it("shows every line to begin with", async () => {
    renderList("acc-1");

    expect(screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("true");
    await waitFor(() => expect(mocked.accountLines).toHaveBeenCalledWith("acc-1", "", EMPTY_FILTER));
  });

  it.each([
    ["Without ignored", "hideIgnored"],
    ["Open", "open"],
  ] as const)("asks for the lines again with show %s when it is chosen", async (name, show) => {
    renderList("acc-1");

    await userEvent.click(screen.getByRole("button", { name }));

    expect(screen.getByRole("button", { name }).getAttribute("aria-pressed")).toBe("true");
    await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { show, conditions: [] }));
  });

  describe("conditions", () => {
    it("asks for the lines with an amount condition once its value is typed", async () => {
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Amount");
      await userEvent.type(screen.getByRole("textbox", { name: "Amount" }), "50");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { show: "all", conditions: [{ field: "amount", op: "above", value: "50" }] }));
    });

    it("asks for the lines with the operator chosen for an amount", async () => {
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Amount");
      await choose(userEvent, "Operator", "<");
      await userEvent.type(screen.getByRole("textbox", { name: "Amount" }), "9");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { show: "all", conditions: [{ field: "amount", op: "below", value: "9" }] }));
    });

    it("asks for the lines in a month chosen from the months of the list", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ months: [{ value: "2026-01", label: "January 2026" }] }));
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Date");
      await choose(userEvent, "Operator", "in");
      await choose(userEvent, "Choose a month", "January 2026");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { show: "all", conditions: [{ field: "date", op: "inMonth", value: "2026-01" }] }));
    });

    it("shows the number of conditions in the badge of the Filter button", async () => {
      renderList("acc-1");
      expect(screen.queryByLabelText(/^\d+ conditions?$/)).toBeNull();
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      expect(screen.getByLabelText("1 condition")).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      expect(screen.getByLabelText("2 conditions")).toBeTruthy();
    });

    it("removes one condition with its remove button", async () => {
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

      await userEvent.click(screen.getAllByRole("button", { name: "Remove condition" })[0]);

      expect(screen.getByLabelText("1 condition")).toBeTruthy();
    });

    it("removes every condition with Clear and keeps the chosen show", async () => {
      useStore.setState({ lineFilter: { show: "open", conditions: [{ field: "description", text: "market" }, { field: "amount", op: "above", value: "5" }] } });
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Clear" }));

      expect(screen.queryByLabelText(/^\d+ conditions?$/)).toBeNull();
      expect(screen.getByText("No conditions: every line shows.")).toBeTruthy();
      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { show: "open", conditions: [] }));
    });

    it("disables Clear while there are no conditions", async () => {
      renderList("acc-1");
      await openFilter();

      expect(screen.getByRole<HTMLButtonElement>("button", { name: "Clear" }).disabled).toBe(true);
    });
  });

  describe("field choices", () => {
    it("offers the Account field on the list of all accounts", async () => {
      renderList(null);
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

      expect(await popUpOptions(userEvent, "Field")).toEqual(["Account", "Description", "Amount", "Date"]);
    });

    it("leaves out the Account field on one account's list", async () => {
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

      expect(await popUpOptions(userEvent, "Field")).toEqual(["Description", "Amount", "Date"]);
    });

    it("asks for the lines of the accounts ticked in an Account condition", async () => {
      renderList(null);
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Account");

      await userEvent.click(await screen.findByRole("checkbox", { name: "Savings" }));

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith(null, "", { show: "all", conditions: [{ field: "account", ids: ["acc-2"] }] }));
    });
  });

  it("closes the panel with Escape and keeps the conditions", async () => {
    renderList("acc-1");
    await openFilter();
    await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Show lines where" })).toBeNull();
    expect(screen.getByLabelText("1 condition")).toBeTruthy();
  });

  it("closes the panel with Done", async () => {
    renderList("acc-1");
    await openFilter();

    await userEvent.click(screen.getByRole("button", { name: "Done" }));

    expect(screen.queryByRole("dialog", { name: "Show lines where" })).toBeNull();
  });
});

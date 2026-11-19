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
import { accountLines, lineView, statementGroup } from "../../test/statements";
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
  describe("the toggle for lines waiting for a decision", () => {
    const toggle = () => screen.getByRole("button", { name: "Only lines waiting for a decision" });

    it("is off to begin with, asking for every line", async () => {
      renderList("acc-1");

      expect(toggle().getAttribute("aria-pressed")).toBe("false");
      await waitFor(() => expect(mocked.accountLines).toHaveBeenCalledWith("acc-1", "", EMPTY_FILTER));
    });

    it("asks for the open lines again once it is pressed", async () => {
      renderList("acc-1");

      await userEvent.click(toggle());

      expect(toggle().getAttribute("aria-pressed")).toBe("true");
      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: true, conditions: [] }));
    });

    it("returns to unpressed and shows every line again when clicked a second time", async () => {
      mocked.accountLines.mockImplementation(async (_id, _query, filter) =>
        accountLines({ groups: [statementGroup({ lines: [lineView({ title: filter.open ? "Waiting Line" : "Example Market" })] })] }),
      );
      renderList("acc-1");
      expect(await screen.findByText("Example Market")).toBeTruthy();

      await userEvent.click(toggle());
      expect(await screen.findByText("Waiting Line")).toBeTruthy();
      await userEvent.click(toggle());

      expect(toggle().getAttribute("aria-pressed")).toBe("false");
      expect(await screen.findByText("Example Market")).toBeTruthy();
      expect(screen.queryByText("Waiting Line")).toBeNull();
    });

    it("keeps the conditions while it flips", async () => {
      useStore.setState({ lineFilter: { open: false, conditions: [{ field: "noReceipt" }] } });
      renderList("acc-1");

      await userEvent.click(toggle());

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: true, conditions: [{ field: "noReceipt" }] }));
    });
  });

  describe("conditions", () => {
    it("asks for the lines with an amount condition once its value is typed", async () => {
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await userEvent.type(screen.getByRole("textbox", { name: "Amount" }), "50");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field: "amount", op: "above", value: "50" }] }));
    });

    it("asks for the lines with the operator chosen for an amount", async () => {
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Operator", "<");
      await userEvent.type(screen.getByRole("textbox", { name: "Amount" }), "9");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field: "amount", op: "below", value: "9" }] }));
    });

    it("asks for the lines in a month chosen from the months of the list", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ months: [{ value: "2026-01", label: "January 2026" }] }));
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Date");
      await choose(userEvent, "Operator", "in");
      await choose(userEvent, "Choose a month", "January 2026");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field: "date", op: "inMonth", value: "2026-01" }] }));
    });

    it("asks for the incoming lines with a Direction condition, outgoing once chosen", async () => {
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

      await choose(userEvent, "Field", "Direction");
      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field: "direction", value: "incoming" }] }));

      await choose(userEvent, "Direction", "Outgoing");
      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field: "direction", value: "outgoing" }] }));
    });

    it("asks for the lines counting as the item chosen in a Counts as condition", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ countsAs: [{ value: "item:literature", label: "Literature" }] }));
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Counts as");

      await choose(userEvent, "Counts as", "Literature");

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field: "countsAs", value: "item:literature" }] }));
    });

    it("offers the choices of the list in a Counts as condition after the prompt", async () => {
      mocked.accountLines.mockResolvedValue(accountLines({ countsAs: [{ value: "item:literature", label: "Literature" }] }));
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Counts as");

      expect(await popUpOptions(userEvent, "Counts as")).toEqual(["Choose an item or subscription", "Literature"]);
    });

    it.each([
      ["Without receipt", "noReceipt"],
      ["Without ignored", "notIgnored"],
    ] as const)("asks for the lines with a %s condition that needs no value", async (name, field) => {
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

      await choose(userEvent, "Field", name);

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: false, conditions: [{ field }] }));
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(screen.getByLabelText("1 condition")).toBeTruthy();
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

    it("removes every condition with Clear and keeps the open toggle", async () => {
      useStore.setState({ lineFilter: { open: true, conditions: [{ field: "amount", op: "below", value: "100" }, { field: "amount", op: "above", value: "5" }] } });
      renderList("acc-1");
      await openFilter();

      await userEvent.click(screen.getByRole("button", { name: "Clear" }));

      expect(screen.queryByLabelText(/^\d+ conditions?$/)).toBeNull();
      expect(screen.getByText("No conditions: every line shows.")).toBeTruthy();
      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith("acc-1", "", { open: true, conditions: [] }));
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

      expect(await popUpOptions(userEvent, "Field")).toEqual(["Account", "Amount", "Date", "Direction", "Counts as", "Without receipt", "Without ignored"]);
    });

    it("leaves out the Account field on one account's list", async () => {
      renderList("acc-1");
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));

      expect(await popUpOptions(userEvent, "Field")).toEqual(["Amount", "Date", "Direction", "Counts as", "Without receipt", "Without ignored"]);
    });

    it("asks for the lines of the accounts ticked in an Account condition", async () => {
      renderList(null);
      await openFilter();
      await userEvent.click(screen.getByRole("button", { name: "Add condition" }));
      await choose(userEvent, "Field", "Account");

      await userEvent.click(await screen.findByRole("checkbox", { name: "Savings" }));

      await waitFor(() => expect(mocked.accountLines).toHaveBeenLastCalledWith(null, "", { open: false, conditions: [{ field: "account", ids: ["acc-2"] }] }));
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

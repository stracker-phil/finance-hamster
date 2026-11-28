import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { choose, popUpValue, withMenus } from "../test/popup";
import { renderWithQuery } from "../test/renderWithQuery";
import { ACTIONS, reviewQueue } from "../test/review";
import { lineDetails, lineView } from "../test/statements";
import { ChangeLineSheet } from "./ChangeLineSheet";

const mocked = vi.mocked(api, true);

const SUBSCRIPTIONS = [
  { id: "sub-1", name: "Lumen AI", letter: "L", tone: 0 },
  { id: "sub-2", name: "Pixel Cloud", letter: "P", tone: 1 },
];

function renderSheet(patch: Parameters<typeof lineView>[0] = {}, onClose = vi.fn()) {
  renderWithQuery(withMenus(<ChangeLineSheet line={lineView(patch)} onClose={onClose} />));
  return onClose;
}

const pressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed");
const save = () => screen.getByRole<HTMLButtonElement>("button", { name: "Save" });

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [] });
  mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], subscriptions: SUBSCRIPTIONS }));
  mocked.reviewDecide.mockResolvedValue("Change Example Market");
  mocked.lineDetails.mockResolvedValue(lineDetails());
});

describe("ChangeLineSheet", () => {
  describe("the line's facts", () => {
    it("shows the title and the amount large", () => {
      renderSheet();

      expect(screen.getByRole("dialog", { name: "What is this line?" })).toBeTruthy();
      expect(screen.getByText("Example Market")).toBeTruthy();
      expect(screen.getByText("−€22.48")).toBeTruthy();
    });

    it("asks for the details of the line by its id", async () => {
      renderSheet({ id: "line-7" });

      await screen.findByText("Private · Tue, 10 Nov 2026");
      expect(mocked.lineDetails).toHaveBeenCalledWith("line-7");
    });

    it("shows the account name with the full date", async () => {
      mocked.lineDetails.mockResolvedValue(lineDetails({ accountName: "Savings", accountLetter: "S", date: "Wed, 4 Nov 2026" }));
      renderSheet();

      expect(await screen.findByText("Savings · Wed, 4 Nov 2026")).toBeTruthy();
      expect(screen.getByText("S")).toBeTruthy();
    });

    it("shows the booking text with its line breaks", async () => {
      mocked.lineDetails.mockResolvedValue(lineDetails({ raw: "Example Market\nCard payment\nRef 0042" }));
      renderSheet();

      const raw = await screen.findByText((_, el) => el?.tagName === "PRE" && el.textContent === "Example Market\nCard payment\nRef 0042");
      expect(raw).toBeTruthy();
    });

    it("shows the foreign amount beside the amount of a card payment", () => {
      renderSheet({ amount: "−€22.10", original: "USD 24.00" });

      expect(screen.getByText("USD 24.00")).toBeTruthy();
    });

    it("shows the title, amount and short date while the details are not there yet", () => {
      mocked.lineDetails.mockReturnValue(new Promise(() => {}));
      renderSheet();

      expect(screen.getByText("Example Market")).toBeTruthy();
      expect(screen.getByText("−€22.48")).toBeTruthy();
      expect(screen.getByText("10 Nov")).toBeTruthy();
      expect(screen.queryByText(/Card payment/)).toBeNull();
    });
  });

  describe("linked documents", () => {
    it("lists each as a Document row with a link button named after its title", () => {
      renderSheet({ documents: [{ id: "doc-1", title: "Demo Desk Lamp" }, { id: "doc-2", title: "Demo Monitor Stand" }] });

      expect(screen.getByRole("button", { name: "Demo Desk Lamp" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Demo Monitor Stand" })).toBeTruthy();
      expect(screen.getAllByText(/^Document:/)).toHaveLength(2);
    });

    it("opens the document's page and closes the sheet when its link is clicked", async () => {
      useStore.setState({ route: HOME });
      const onClose = renderSheet({ documents: [{ id: "doc-1", title: "Demo Desk Lamp" }] });

      await userEvent.click(screen.getByRole("button", { name: "Demo Desk Lamp" }));

      expect(onClose).toHaveBeenCalled();
      expect(useStore.getState().route).toEqual({ page: "document", documentId: "doc-1", year: null });
    });

    it("shows no Document row for a line without documents", () => {
      renderSheet();

      expect(screen.queryByText(/^Document:/)).toBeNull();
    });
  });

  describe("preselection", () => {
    it.each([
      ["anv", "ANV"],
      ["subscription", "Subscription"],
      ["ignore", "Ignore"],
    ] as const)("presses the %s action the line carries", async (action, pressedName) => {
      renderSheet({ action });

      await waitFor(() => expect(pressed(pressedName)).toBe("true"));
      for (const name of ["ANV", "Subscription", "Ignore"]) expect(pressed(name)).toBe(String(name === pressedName));
    });

    it("takes the action from the line, not from its status", async () => {
      renderSheet({ status: "ignored", action: "anv" });

      await waitFor(() => expect(pressed("ANV")).toBe("true"));
      expect(pressed("Ignore")).toBe("false");
    });

    it("names the actions as Rust's queue does", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], actions: ACTIONS.map((a) => (a.action === "ignore" ? { ...a, label: "Ignorieren" } : a)) }));
      renderSheet({ action: "ignore" });

      expect((await screen.findByRole("button", { name: "Ignorieren" })).getAttribute("aria-pressed")).toBe("true");
      expect(screen.queryByRole("button", { name: "Ignore" })).toBeNull();
    });

    it("shows the item of an ANV line", async () => {
      renderSheet({ action: "anv", itemKey: "kz-720" });

      await waitFor(() => expect(popUpValue("Counts as")).toBe("KZ 720 · Professional literature"));
    });

    it("shows the subscription of a subscription line", async () => {
      renderSheet({ action: "subscription", subscriptionId: "sub-2" });

      await waitFor(() => expect(popUpValue("Choose a subscription")).toBe("Pixel Cloud"));
    });
  });

  describe("the Save button", () => {
    it.each([
      ["an ANV line without an item", { action: "anv" }],
      ["a subscription line without a subscription", { action: "subscription" }],
      ["an ignored line", { action: "ignore" }],
    ] as const)("is enabled for a waiting %s, as Rust says what is missing", (_name, patch) => {
      renderSheet({ ...patch, status: "review" });

      expect(save().disabled).toBe(false);
    });

    it.each([
      ["an ANV line", { action: "anv", itemKey: "kz-169" }],
      ["a subscription line", { action: "subscription", subscriptionId: "sub-1" }],
      ["an ignored line", { action: "ignore" }],
    ] as const)("is disabled when %s is opened unchanged", async (_name, patch) => {
      renderSheet({ ...patch, status: patch.action === "ignore" ? "ignored" : patch.action });

      await screen.findByRole("button", { name: "ANV" });
      expect(save().disabled).toBe(true);
    });

    it("is enabled after switching to Subscription before one is chosen", async () => {
      renderSheet({ action: "anv", itemKey: "kz-169" });

      await userEvent.click(await screen.findByRole("button", { name: "Subscription" }));

      expect(save().disabled).toBe(false);
    });

    it("is enabled after choosing another ANV item", async () => {
      renderSheet({ action: "anv", status: "anv", itemKey: "kz-169" });
      await screen.findByRole("button", { name: "ANV" });

      await choose(userEvent, "Counts as", "KZ 720 · Professional literature");

      expect(save().disabled).toBe(false);
    });

    it("is enabled after choosing another subscription", async () => {
      renderSheet({ action: "subscription", status: "subscription", subscriptionId: "sub-1" });
      await screen.findByRole("button", { name: "ANV" });

      await choose(userEvent, "Choose a subscription", "Pixel Cloud");

      expect(save().disabled).toBe(false);
    });

    it("is disabled again after switching back to the line's own action", async () => {
      renderSheet({ action: "ignore", status: "ignored" });
      await userEvent.click(await screen.findByRole("button", { name: "Subscription" }));

      await userEvent.click(screen.getByRole("button", { name: "Ignore" }));

      expect(save().disabled).toBe(true);
    });
  });

  describe("saving", () => {
    it("sends the chosen item for ANV, then closes with an Undo toast", async () => {
      const onClose = renderSheet({ id: "line-4", action: "ignore" });
      await userEvent.click(await screen.findByRole("button", { name: "ANV" }));
      await choose(userEvent, "Counts as", "KZ 720 · Professional literature");

      await userEvent.click(save());

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-4", "anv", "kz-720", null, false, null);
      await waitFor(() => expect(onClose).toHaveBeenCalled());
      expect(useStore.getState().toasts.at(-1)).toMatchObject({ kind: "success", message: "Change Example Market", action: { label: "Undo" } });
    });

    it("sends the chosen subscription", async () => {
      renderSheet({ id: "line-4", action: "ignore" });
      await userEvent.click(await screen.findByRole("button", { name: "Subscription" }));
      await choose(userEvent, "Choose a subscription", "Lumen AI");

      await userEvent.click(save());

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-4", "subscription", null, "sub-1", false, null);
    });

    it("sends Ignore without an item or subscription even for a line that had one", async () => {
      renderSheet({ id: "line-4", action: "anv", itemKey: "kz-169" });
      await userEvent.click(await screen.findByRole("button", { name: "Ignore" }));

      await userEvent.click(save());

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-4", "ignore", null, null, false, null);
    });

    it("sends the line's own item for a waiting line that already carries one", async () => {
      renderSheet({ id: "line-4", status: "review", action: "anv", itemKey: "kz-169" });

      await userEvent.click(save());

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-4", "anv", "kz-169", null, false, null);
    });

    it("sends one decision when Save is double-clicked", async () => {
      mocked.reviewDecide.mockReturnValue(new Promise(() => {}));
      renderSheet({ id: "line-4", status: "review", action: "ignore" });

      await userEvent.dblClick(save());

      expect(mocked.reviewDecide.mock.calls).toEqual([["line-4", "ignore", null, null, false, null]]);
    });

    it("keeps the sheet open and shows the error inline, with no toast, when saving fails", async () => {
      mocked.reviewDecide.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      const onClose = renderSheet({ status: "review", action: "ignore" });

      await userEvent.click(save());

      expect((await screen.findByRole("alert")).textContent).toBe("Disk full");
      expect(onClose).not.toHaveBeenCalled();
      expect(useStore.getState().toasts).toEqual([]);
    });
  });

  describe("a refusal from Rust that names a field", () => {
    const refuse = () => mocked.reviewDecide.mockRejectedValue({ kind: "invalid_input", message: "x", code: null, field: { path: "review.item", message: "Choose the item it counts as" } });

    it("shows its message inline, keeps the sheet open and raises no toast", async () => {
      refuse();
      const onClose = renderSheet({ status: "review", action: "anv" });

      await userEvent.click(save());

      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toBe("Choose the item it counts as");
      expect(onClose).not.toHaveBeenCalled();
      expect(useStore.getState().toasts).toEqual([]);
    });

    it("goes away when the action is switched", async () => {
      refuse();
      renderSheet({ status: "review", action: "anv" });
      await userEvent.click(save());
      await screen.findByRole("alert");

      await userEvent.click(screen.getByRole("button", { name: "Ignore" }));

      expect(screen.queryByRole("alert")).toBeNull();
    });
  });

  it("closes without deciding with Cancel", async () => {
    const onClose = renderSheet({ action: "anv", itemKey: "kz-169" });

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onClose).toHaveBeenCalled();
    expect(mocked.reviewDecide).not.toHaveBeenCalled();
  });
});

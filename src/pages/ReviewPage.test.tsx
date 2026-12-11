import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { installPageKeys, shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useEvents } from "../queries/useEvents";
import { HOME, type Route } from "../state/route";
import { useStore } from "../state/store";
import { EMPTY_FILTER } from "../statements/filter/conditions";
import { events } from "../test/apiMock";
import { choose as choosePopUp, popUpOptions, popUpValue, withMenus } from "../test/popup";
import { renderWithQuery } from "../test/renderWithQuery";
import { ACTIONS, reviewLine, reviewQueue } from "../test/review";
import { planChanged, planForm, subscriptionDetail, subscriptionForm } from "../test/subscriptions";
import { useWindowKeys } from "../shell/useWindowKeys";
import { ReviewPage } from "./ReviewPage";

const mocked = vi.mocked(api, true);

/** The page as the shell shows it: the line shown is the route's. */
function Page() {
  useEvents();
  const route = useStore((s) => s.route);
  const accountId = route.page === "review" ? route.accountId : undefined;
  return <ReviewPage key={accountId ?? ""} lineId={route.page === "review" ? route.lineId : undefined} accountId={accountId} batch={route.page === "review" ? route.batch : undefined} />;
}

const render = () => renderWithQuery(withMenus(<Page />));

/** The page inside the window's own keys, beside a row of the page's list. */
function PageInWindow() {
  useWindowKeys();
  return (
    <section className="page" aria-label="Page">
      <button data-row="">Other row</button>
      <Page />
    </section>
  );
}

async function emitDataChanged(tables: string[]) {
  await waitFor(() => expect(events.listening("data_changed")).toBeGreaterThan(0));
  await act(async () => events.emit("data_changed", { tables }));
}

const itemPicker = () => screen.getByRole("button", { name: "Counts as" });
const noPickers = () => {
  expect(screen.queryByRole("button", { name: "Counts as" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Subscription" })).toBeNull();
};
const radio = (name: string) => screen.getByRole("radio", { name });
const choose = (name: string) => userEvent.click(radio(name));
const confirmButton = (label: string) => screen.getByRole<HTMLButtonElement>("button", { name: (name) => name.startsWith(label) });
const confirm = (label: string) => userEvent.click(confirmButton(label));
const waitForLine = () => screen.findByRole("heading", { name: "Example Bookshop" });

beforeEach(() => {
  vi.clearAllMocks();
  mocked.listen.mockImplementation(events.listen);
  useStore.setState({ route: { page: "review" }, back: [], forward: [], subscriptionSheet: null });
  mocked.reviewQueue.mockResolvedValue(reviewQueue());
  mocked.reviewDecide.mockResolvedValue("ANV: Example Bookshop");
  return installPageKeys();
});

describe("ReviewPage", () => {
  describe("the line card", () => {
    it("shows the line's account, date, title, amount and raw text", async () => {
      render();

      expect(await waitForLine()).toBeTruthy();
      expect(screen.getByText("Private · Tue, 10 Nov")).toBeTruthy();
      expect(screen.getByText("−€34.90")).toBeTruthy();
      expect(screen.getByText(/Booking text 4711/)).toBeTruthy();
    });

    it("offers ANV, Subscription and Ignore with their keys as a radio group, none picked", async () => {
      render();

      expect(await screen.findByRole("radiogroup", { name: "What is this line?" })).toBeTruthy();
      for (const name of ["ANV (A)", "Subscription (S)", "Ignore (I)"]) expect(radio(name).getAttribute("aria-checked")).toBe("false");
    });

    it("reads Decide, disabled, and says nothing is decided while nothing is picked", async () => {
      render();

      await waitForLine();
      expect(confirmButton("Decide").disabled).toBe(true);
      expect(screen.getByText("Nothing is decided until you confirm.")).toBeTruthy();
    });

    it("hints at the keys to pick, confirm and skip", async () => {
      render();

      expect(await screen.findByText(/pick · confirm · skip/)).toBeTruthy();
    });

    it("says a single remaining line needs a decision in the singular", async () => {
      render();

      expect(await screen.findByText("1 line needs your decision")).toBeTruthy();
    });

    it("counts the lines still in the queue", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine(), reviewLine({ id: "line-2", title: "Example Cinema" })] }));

      render();

      expect(await screen.findByText("2 lines need your decision")).toBeTruthy();
    });
  });

  describe("the suggestion", () => {
    it("starts with the suggested choice picked and says it repeats an earlier decision", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ suggestion: "subscription" })] }));

      render();

      await waitForLine();
      expect(radio("Subscription (S)").getAttribute("aria-checked")).toBe("true");
      expect(radio("ANV (A)").getAttribute("aria-checked")).toBe("false");
      expect(radio("Subscription (S)").textContent).toContain("Suggested, as before");
      expect(radio("ANV (A)").textContent).not.toContain("Suggested, as before");
      expect(confirmButton("Set Up Subscription…").disabled).toBe(false);
    });

    it("suggests nothing when the key has no earlier decision", async () => {
      render();

      await waitForLine();
      expect(screen.queryByText("Suggested, as before")).toBeNull();
    });

    it("prefills the item last used for the key and says why", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ suggestion: "anv", itemKey: "kz-720", itemWhy: "last used for Example Bookshop" })] }));

      render();

      expect(await screen.findByText("last used for Example Bookshop")).toBeTruthy();
      expect(popUpValue("Counts as")).toBe("KZ 720 · Professional literature");
    });

    it("leaves the item unchosen when none was used before", async () => {
      render();
      await waitForLine();

      await choose("ANV (A)");

      expect(popUpValue("Counts as")).toBe("Choose an item");
    });
  });

  describe("picking and confirming", () => {
    it("only picks a choice on click and sends nothing", async () => {
      render();
      await waitForLine();

      await choose("Ignore (I)");

      expect(radio("Ignore (I)").getAttribute("aria-checked")).toBe("true");
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
    });

    it("says what Ignore will do and sends it only on confirm", async () => {
      render();
      await waitForLine();

      await choose("Ignore (I)");
      expect(screen.getByText("It stays in the statement and needs nothing more.")).toBeTruthy();
      await confirm("Ignore Line");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "ignore", null, null, false, null);
    });

    it("blocks ANV until an item is chosen", async () => {
      render();
      await waitForLine();

      await choose("ANV (A)");

      expect(confirmButton("Count as ANV").disabled).toBe(true);
      expect(screen.getByText("Choose the item it counts as")).toBeTruthy();
    });

    it("blocks ANV with the message Rust sends while no item is picked, and nothing else", async () => {
      const actions = ACTIONS.map((a) => (a.action === "anv" ? { ...a, missing: "Pick an item first" } : a));
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ actions }));
      render();
      await waitForLine();

      await choose("Subscription (S)");
      expect(confirmButton("Set Up Subscription…").disabled).toBe(false);
      await choose("Ignore (I)");
      expect(confirmButton("Ignore Line").disabled).toBe(false);
      await choose("ANV (A)");
      expect(confirmButton("Count as ANV").disabled).toBe(true);
      expect(screen.getByText("Pick an item first")).toBeTruthy();

      await choosePopUp(userEvent, "Counts as", "KZ 169 · Digital work equipment");

      expect(confirmButton("Count as ANV").disabled).toBe(false);
      expect(screen.queryByText("Pick an item first")).toBeNull();
    });

    it("names and hints the choices as Rust's actions say", async () => {
      const actions = ACTIONS.map((a) => (a.action === "ignore" ? { ...a, label: "Ignorieren", hint: "Nicht relevant" } : a));
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ actions }));
      render();
      await waitForLine();

      expect(radio("Ignorieren (I)").textContent).toContain("Nicht relevant");
      expect(screen.queryByRole("radio", { name: "Ignore (I)" })).toBeNull();
    });

    it("offers Always only for the actions Rust says make a rule", async () => {
      const actions = ACTIONS.map((a) => (a.action === "ignore" ? { ...a, makesRule: false } : a));
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ actions }));
      render();
      await waitForLine();

      await choose("Ignore (I)");
      expect(screen.queryByRole("checkbox")).toBeNull();

      await choose("ANV (A)");
      expect(screen.getByRole("checkbox")).toBeTruthy();
    });

    it("sends the chosen item with ANV and names it in the outcome", async () => {
      render();
      await waitForLine();

      await choose("ANV (A)");
      await choosePopUp(userEvent, "Counts as", "KZ 169 · Digital work equipment");
      expect(popUpValue("Counts as")).toBe("KZ 169 · Digital work equipment");
      expect(screen.getByText("It counts for KZ 169 · Digital work equipment in its tax year.")).toBeTruthy();
      await confirm("Count as ANV");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "anv", "kz-169", null, false, null);
    });

    it("sends the always flag and names the term in the outcome", async () => {
      render();
      await waitForLine();

      await choose("Ignore (I)");
      await userEvent.click(screen.getByRole("checkbox", { name: "Also decide every line containing EXAMPLEBOOKS this way" }));
      expect(screen.getByText("It stays in the statement and needs nothing more, and so will every line containing EXAMPLEBOOKS, also in future statements.")).toBeTruthy();
      await confirm("Ignore Line");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "ignore", null, null, true, null);
    });

    it("sends the prefilled item when the owner keeps it", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ suggestion: "anv", itemKey: "kz-720", itemWhy: "last used for Example Bookshop" })] }));
      render();
      await waitForLine();

      await confirm("Count as ANV");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "anv", "kz-720", null, false, null);
    });

    it("keeps the prefilled item when it is chosen again in the picker", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ suggestion: "anv", itemKey: "kz-720", itemWhy: "last used for Example Bookshop" })] }));
      render();
      await waitForLine();

      await choosePopUp(userEvent, "Counts as", "KZ 720 · Professional literature");

      expect(screen.getByText("last used for Example Bookshop")).toBeTruthy();
      await confirm("Count as ANV");
      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "anv", "kz-720", null, false, null);
    });

    it("shows the item picker only for ANV and the Always checkbox only for ANV and Ignore", async () => {
      render();
      await waitForLine();
      noPickers();
      expect(screen.queryByRole("checkbox")).toBeNull();

      await choose("ANV (A)");
      expect(itemPicker()).toBeTruthy();
      expect(screen.getByRole("checkbox")).toBeTruthy();

      await choose("Ignore (I)");
      expect(screen.queryByRole("button", { name: "Counts as" })).toBeNull();
      expect(screen.getByRole("checkbox")).toBeTruthy();

      await choose("Subscription (S)");
      expect(screen.queryByRole("button", { name: "Counts as" })).toBeNull();
      expect(screen.queryByRole("checkbox")).toBeNull();
    });

    it.each([
      ["a", "ANV (A)"],
      ["s", "Subscription (S)"],
      ["i", "Ignore (I)"],
    ])("picks with the %s key and sends nothing", async (key, name) => {
      render();
      await waitForLine();

      await userEvent.keyboard(key);

      expect(radio(name).getAttribute("aria-checked")).toBe("true");
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
    });

    it("confirms the picked choice with Return", async () => {
      render();
      await waitForLine();

      await userEvent.keyboard("i");
      await userEvent.keyboard("{Enter}");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "ignore", null, null, false, null);
    });

    it("sends nothing on Return while nothing is picked or ANV has no item", async () => {
      render();
      await waitForLine();

      await userEvent.keyboard("{Enter}");
      await userEvent.keyboard("a");
      await userEvent.keyboard("{Enter}");

      expect(mocked.reviewDecide).not.toHaveBeenCalled();
    });

    it("decides nothing for the repeats of a held Return, only for a fresh press", async () => {
      render();
      await waitForLine();
      await userEvent.keyboard("i");

      fireEvent.keyDown(document.body, { key: "Enter", repeat: true });
      fireEvent.keyDown(document.body, { key: "Enter", repeat: true });
      expect(mocked.reviewDecide).not.toHaveBeenCalled();

      fireEvent.keyDown(document.body, { key: "Enter" });
      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "ignore", null, null, false, null);
    });

    it("sends one decision for a line when Return is pressed again before the queue is read anew", async () => {
      render();
      await waitForLine();
      await userEvent.keyboard("i");
      await userEvent.keyboard("{Enter}");
      await waitFor(() => expect(shownToasts()).toHaveLength(1));

      await userEvent.keyboard("{Enter}");

      expect(mocked.reviewDecide.mock.calls).toHaveLength(1);
    });

    it("toasts the returned label with an Undo that undoes the decision", async () => {
      mocked.undo.mockResolvedValue("ANV: Example Bookshop");
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ suggestion: "anv", itemKey: "kz-720" })] }));
      render();
      await waitForLine();

      await confirm("Count as ANV");

      const toast = await waitFor(() => {
        const t = shownToasts().at(-1);
        expect(t?.message).toBe("ANV: Example Bookshop");
        return t!;
      });
      expect(toast.kind).toBe("success");
      expect(toast.action?.label).toBe("Undo");
      await act(async () => toast.action!.run());
      await waitFor(() => expect(mocked.undo).toHaveBeenCalled());
      await waitFor(() => expect(shownToasts().at(-1)?.message).toBe("Undid ANV: Example Bookshop"));
    });

    it("says there was nothing to undo when Undo finds no change", async () => {
      mocked.undo.mockResolvedValue(null);
      render();
      await waitForLine();
      await choose("Ignore (I)");
      await confirm("Ignore Line");
      const toast = await waitFor(() => {
        const t = shownToasts().at(-1);
        expect(t?.action?.label).toBe("Undo");
        return t!;
      });

      await act(async () => toast.action!.run());

      await waitFor(() => expect(shownToasts().at(-1)).toMatchObject({ kind: "info", message: "Nothing to undo" }));
    });

    it("shows an error toast when Undo fails", async () => {
      mocked.undo.mockRejectedValue({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null });
      render();
      await waitForLine();
      await choose("Ignore (I)");
      await confirm("Ignore Line");
      const toast = await waitFor(() => {
        const t = shownToasts().at(-1);
        expect(t?.action?.label).toBe("Undo");
        return t!;
      });

      await act(async () => toast.action!.run());

      await waitFor(() => expect(shownToasts().at(-1)).toMatchObject({ kind: "error", message: "Tax year 2026 is closed" }));
    });

    it("shows the field message and focuses the item when Rust refuses the item", async () => {
      mocked.reviewDecide.mockRejectedValue({ kind: "invalid_input", message: "Invalid input", code: null, field: { path: "review.item", message: "Choose an item for ANV." } });
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ suggestion: "anv", itemKey: "kz-720" })] }));
      render();
      await waitForLine();

      await confirm("Count as ANV");

      expect((await screen.findByRole("alert")).textContent).toBe("Choose an item for ANV.");
      expect(document.activeElement).toBe(itemPicker());
    });

    it("shows the message of any other error inline, raises no toast and keeps the line", async () => {
      mocked.reviewDecide.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      render();
      await waitForLine();
      await choose("Ignore (I)");

      await confirm("Ignore Line");

      expect((await screen.findByRole("alert")).textContent).toBe("Disk full");
      expect(screen.getByRole("heading", { name: "Example Bookshop" })).toBeTruthy();
      expect(shownToasts()).toEqual([]);
    });

    it("shows a refusal on that line's card only, not on the line skipped to", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine(), reviewLine({ id: "line-2", title: "Example Cinema" })] }));
      mocked.reviewDecide.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      render();
      await waitForLine();
      await choose("Ignore (I)");
      await confirm("Ignore Line");
      await screen.findByRole("alert");

      await userEvent.click(screen.getByRole("button", { name: "Skip →" }));
      await screen.findByRole("heading", { name: "Example Cinema" });
      expect(screen.queryByRole("alert")).toBeNull();

      await userEvent.click(screen.getByRole("button", { name: "← Previous" }));
      expect((await screen.findByRole("alert")).textContent).toBe("Disk full");
    });

    it("clears a refusal when another choice is picked", async () => {
      mocked.reviewDecide.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      render();
      await waitForLine();
      await choose("Ignore (I)");
      await confirm("Ignore Line");
      await screen.findByRole("alert");

      await choose("Subscription (S)");

      expect(screen.queryByRole("alert")).toBeNull();
    });
  });

  describe("deciding Subscription", () => {
    const pickSubscription = (name: string) => choosePopUp(userEvent, "Subscription", name);
    const lumen = { id: "sub-1", name: "Lumen AI", letter: "L", tone: 1 };

    beforeEach(() => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ subscriptions: [lumen] }));
      mocked.subscriptionNewForm.mockResolvedValue(subscriptionForm({ name: "Example Bookshop", matchText: "EXAMPLEBOOKS" }));
      mocked.reviewDecide.mockResolvedValue("Subscription: Lumen AI");
    });

    it("offers a new subscription by default and the existing ones as choices", async () => {
      render();
      await waitForLine();

      await choose("Subscription (S)");

      expect(popUpValue("Subscription")).toBe("A new subscription…");
      expect(await popUpOptions(userEvent, "Subscription")).toEqual(["A new subscription…", "Lumen AI"]);
      expect(screen.getByText("Opens New Subscription with this line, to check before saving.")).toBeTruthy();
    });

    it("says a new subscription will find its charges by the line's key", async () => {
      render();
      await waitForLine();

      await choose("Subscription (S)");

      expect(screen.getByText(/It will find its charges by/).textContent).toBe("It will find its charges by EXAMPLEBOOKS");
    });

    it("opens the New sheet from the line on confirm, keeping the line as its source", async () => {
      render();
      await waitForLine();
      await choose("Subscription (S)");

      await confirm("Set Up Subscription…");

      await waitFor(() => expect(useStore.getState().subscriptionSheet).toEqual({ kind: "new", form: subscriptionForm({ name: "Example Bookshop", matchText: "EXAMPLEBOOKS" }), source: reviewLine() }));
      expect(mocked.subscriptionNewForm).toHaveBeenCalledWith("line-1", null);
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
    });

    it("opens the New sheet on S then Return", async () => {
      render();
      await waitForLine();

      await userEvent.keyboard("s");
      expect(mocked.subscriptionNewForm).not.toHaveBeenCalled();
      await userEvent.keyboard("{Enter}");

      await waitFor(() => expect(useStore.getState().subscriptionSheet?.kind).toBe("new"));
    });

    it("shows an error toast when the line cannot be prefilled", async () => {
      mocked.subscriptionNewForm.mockRejectedValue({ kind: "not_found", message: "Line not found", code: null });
      render();
      await waitForLine();
      await choose("Subscription (S)");

      await confirm("Set Up Subscription…");

      await waitFor(() => expect(shownToasts().at(-1)?.message).toBe("Line not found"));
      expect(useStore.getState().subscriptionSheet).toBeNull();
    });

    it("links the line to the chosen subscription on confirm", async () => {
      render();
      await waitForLine();
      await choose("Subscription (S)");

      await pickSubscription("Lumen AI");
      expect(popUpValue("Subscription")).toBe("Lumen AI");
      expect(screen.getByText("It becomes a charge of Lumen AI.")).toBeTruthy();
      await confirm("Link to Lumen AI");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "subscription", null, "sub-1", false, null);
      expect(mocked.subscriptionNewForm).not.toHaveBeenCalled();
    });

    it("links the chosen subscription on Return", async () => {
      render();
      await waitForLine();
      await choose("Subscription (S)");
      await pickSubscription("Lumen AI");
      await userEvent.click(screen.getByRole("heading", { name: "Example Bookshop" }));

      await userEvent.keyboard("{Enter}");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "subscription", null, "sub-1", false, null);
    });

    it("counts no new rule for a Subscription decision, even when Always was checked for ANV", async () => {
      render();
      await waitForLine();
      await choose("ANV (A)");
      await userEvent.click(screen.getByRole("checkbox", { name: "Also decide every line containing EXAMPLEBOOKS this way" }));
      await choose("Subscription (S)");
      await pickSubscription("Lumen AI");

      await confirm("Link to Lumen AI");
      await waitFor(() => expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "subscription", null, "sub-1", true, null));
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));
      await emitDataChanged(["decisions"]);

      expect(await screen.findByText("1 decided · 0 new rules")).toBeTruthy();
    });

    it("sends no subscription with an ANV decision", async () => {
      render();
      await waitForLine();
      await choose("Subscription (S)");
      await pickSubscription("Lumen AI");

      await choose("ANV (A)");
      await choosePopUp(userEvent, "Counts as", "KZ 169 · Digital work equipment");
      await confirm("Count as ANV");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "anv", "kz-169", null, false, null);
    });
  });

  describe("the Always term", () => {
    const HINT = "Select text above, such as a contract number, to match on it instead.";
    const alwaysBox = (term: string) => screen.getByRole("checkbox", { name: `Also decide every line containing ${term} this way` });

    function selectText(node: Node, text: string) {
      const textNode = node.firstChild!;
      const start = textNode.textContent!.indexOf(text);
      const range = document.createRange();
      range.setStart(textNode, start);
      range.setEnd(textNode, start + text.length);
      const selection = window.getSelection()!;
      selection.removeAllRanges();
      selection.addRange(range);
      fireEvent.mouseUp(node);
    }

    const selectInRaw = (text: string) => selectText(screen.getByText(/Booking text 4711/), text);

    async function renderIgnoring() {
      render();
      await waitForLine();
      await choose("Ignore (I)");
    }

    beforeEach(() => {
      window.getSelection()?.removeAllRanges();
      mocked.rulePreview.mockImplementation((form) => Promise.resolve({ count: 1, text: `Matches ${form.contains.join(" or ")}.`, examples: [] }));
      mocked.subscriptionNewForm.mockResolvedValue(subscriptionForm());
    });

    it("matches the line's key by default and previews what it matches", async () => {
      await renderIgnoring();

      expect(alwaysBox("EXAMPLEBOOKS")).toBeTruthy();
      expect(await screen.findByText("Matches EXAMPLEBOOKS.")).toBeTruthy();
      expect(mocked.rulePreview).toHaveBeenCalledWith(expect.objectContaining({ contains: ["EXAMPLEBOOKS"] }));
      expect(screen.getByText(HINT)).toBeTruthy();
    });

    it("takes the selected text, upper-cased and on one line, as the term", async () => {
      await renderIgnoring();

      selectInRaw("Vienna\nBooking text");

      expect(await screen.findByRole("checkbox", { name: "Also decide every line containing VIENNA BOOKING TEXT this way" })).toBeTruthy();
      expect(await screen.findByText("Matches VIENNA BOOKING TEXT.")).toBeTruthy();
      expect(screen.queryByText(HINT)).toBeNull();
    });

    it("goes back to the key with the Use button", async () => {
      await renderIgnoring();
      selectInRaw("4711");

      await userEvent.click(await screen.findByRole("button", { name: "Use “EXAMPLEBOOKS”" }));

      expect(alwaysBox("EXAMPLEBOOKS")).toBeTruthy();
      expect(screen.getByText(HINT)).toBeTruthy();
      expect(screen.queryByRole("button", { name: /^Use “/ })).toBeNull();
    });

    it("ignores a selection outside the card's text", async () => {
      await renderIgnoring();

      selectText(screen.getByText("What is this line?"), "line");

      expect(alwaysBox("EXAMPLEBOOKS")).toBeTruthy();
      expect(screen.getByText(HINT)).toBeTruthy();
    });

    it("ignores an empty selection", async () => {
      await renderIgnoring();
      selectInRaw("4711");
      await screen.findByRole("button", { name: "Use “EXAMPLEBOOKS”" });

      window.getSelection()!.removeAllRanges();
      fireEvent.mouseUp(screen.getByText(/Booking text 4711/));

      expect(alwaysBox("4711")).toBeTruthy();
    });

    it("keeps the default when the selected text is the key itself", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine({ raw: "examplebooks Vienna" })] }));
      await renderIgnoring();

      selectText(screen.getByText("examplebooks Vienna"), "examplebooks");
      await userEvent.click(alwaysBox("EXAMPLEBOOKS"));
      await confirm("Ignore Line");

      expect(screen.getByText(HINT)).toBeTruthy();
      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "ignore", null, null, true, null);
    });

    it("sends the selected term with an Always decision", async () => {
      await renderIgnoring();

      selectInRaw("4711");
      await userEvent.click(await screen.findByRole("checkbox", { name: "Also decide every line containing 4711 this way" }));
      await confirm("Ignore Line");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "ignore", null, null, true, "4711");
    });

    it("shows the message of a refused term", async () => {
      mocked.reviewDecide.mockRejectedValue({ kind: "invalid_input", message: "Invalid input", code: null, field: { path: "review.term", message: "That text is too short to match on." } });
      await renderIgnoring();
      selectInRaw("4");

      await confirm("Ignore Line");

      expect((await screen.findByRole("alert")).textContent).toBe("That text is too short to match on.");
    });

    it("prefills a new subscription from the selected term", async () => {
      render();
      await waitForLine();
      await choose("Subscription (S)");
      selectInRaw("4711");
      expect((await screen.findByText(/It will find its charges by/)).textContent).toBe("It will find its charges by 4711");

      await confirm("Set Up Subscription…");

      await waitFor(() => expect(mocked.subscriptionNewForm).toHaveBeenCalledWith("line-1", "4711"));
    });

    it("keeps a term and a pick per line", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine(), reviewLine({ id: "line-2", title: "Example Cinema", key: "EXAMPLECINEMA" })] }));
      await renderIgnoring();
      selectInRaw("4711");
      await screen.findByRole("button", { name: "Use “EXAMPLEBOOKS”" });

      await userEvent.click(screen.getByRole("button", { name: "Skip →" }));
      await screen.findByRole("heading", { name: "Example Cinema" });
      expect(radio("Ignore (I)").getAttribute("aria-checked")).toBe("false");
      await choose("Ignore (I)");
      expect(alwaysBox("EXAMPLECINEMA")).toBeTruthy();

      await userEvent.click(screen.getByRole("button", { name: "← Previous" }));
      expect(await screen.findByRole("checkbox", { name: "Also decide every line containing 4711 this way" })).toBeTruthy();
      expect(radio("Ignore (I)").getAttribute("aria-checked")).toBe("true");
    });
  });

  describe("a line whose plan may have changed", () => {
    const line = () => reviewLine({ planChanged: planChanged() });

    beforeEach(() => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [line()], subscriptions: [{ id: "sub-1", name: "Lumen AI", letter: "L", tone: 1 }] }));
      mocked.reviewDecide.mockResolvedValue("Subscription: Lumen AI");
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail());
      mocked.subscriptionNewForm.mockResolvedValue(subscriptionForm());
      mocked.subscriptionPlanForm.mockResolvedValue(planForm());
    });

    const waitForPlan = () => screen.findByText("Another amount.");

    it("asks whether the line is the subscription and offers Yes new price, Yes this once and No instead of ANV, Subscription and Ignore", async () => {
      render();

      expect(await waitForPlan()).toBeTruthy();
      expect(screen.getByRole("radiogroup", { name: "Is this Lumen AI?" })).toBeTruthy();
      expect(screen.getByText(/Lumen AI charged €25.00 instead of €20.00\./)).toBeTruthy();
      for (const name of ["Yes, new price (U)", "Yes, this once (O)", "No (N)"]) expect(radio(name)).toBeTruthy();
      for (const name of ["ANV (A)", "Subscription (S)", "Ignore (I)"]) expect(screen.queryByRole("radio", { name })).toBeNull();
    });

    it("starts with nothing picked and Decide disabled", async () => {
      render();

      await waitForPlan();
      for (const name of ["Yes, new price (U)", "Yes, this once (O)", "No (N)"]) expect(radio(name).getAttribute("aria-checked")).toBe("false");
      expect(radio("Yes, new price (U)").textContent).not.toContain("Suggested, as before");
      expect(confirmButton("Decide").disabled).toBe(true);
    });

    it("says what Yes, new price will do once picked", async () => {
      render();
      await waitForPlan();

      await choose("Yes, new price (U)");

      expect(confirmButton("Update Plan…").disabled).toBe(false);
      expect(screen.getByText(/^Opens Change Plan for Lumen AI at 25.00 EUR from this charge/)).toBeTruthy();
    });

    it("hints that No means not this subscription", async () => {
      render();
      await waitForPlan();

      expect(radio("No (N)").textContent).toContain("Not Lumen AI");
    });

    it("hides the item and subscription pickers and the Always checkbox", async () => {
      render();

      await waitForPlan();
      noPickers();
      expect(screen.queryByRole("checkbox")).toBeNull();
    });

    it("links the line to the subscription as a one-off only on confirm", async () => {
      render();
      await waitForPlan();

      await choose("Yes, this once (O)");
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
      await confirm("Link as One-off");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "subscription", null, "sub-1", false, null);
    });

    it("opens Change Plan with the form Rust made from the charge, and the line as its source", async () => {
      const form = planForm({ amount: "25.00", currency: "EUR", start: "2026-11-10" });
      mocked.subscriptionPlanForm.mockResolvedValue(form);
      render();
      await waitForPlan();
      await choose("Yes, new price (U)");

      await confirm("Update Plan…");

      await waitFor(() => expect(useStore.getState().subscriptionSheet).not.toBeNull());
      expect(mocked.subscriptionPlanForm).toHaveBeenCalledWith("sub-1", "line-1");
      expect(useStore.getState().subscriptionSheet).toEqual({ kind: "plan", id: "sub-1", name: "Lumen AI", currentPlan: "Plus · €20.00 monthly", source: line(), form });
    });

    it("shows a toast and opens no sheet when Rust cannot make the plan form", async () => {
      mocked.subscriptionPlanForm.mockRejectedValue({ kind: "not_found", message: "Line not found", code: null });
      render();
      await waitForPlan();
      await choose("Yes, new price (U)");

      await confirm("Update Plan…");

      await waitFor(() => expect(shownToasts().at(-1)).toMatchObject({ kind: "error", message: "Line not found" }));
      expect(useStore.getState().subscriptionSheet).toBeNull();
    });

    it("shows the error when the subscription cannot be loaded for Update Plan", async () => {
      mocked.subscriptionDetail.mockRejectedValue({ kind: "not_found", message: "Subscription not found", code: null });
      render();
      await waitForPlan();
      await choose("Yes, new price (U)");

      await confirm("Update Plan…");

      expect((await screen.findByRole("alert")).textContent).toBe("Subscription not found");
    });

    it("opens Change Plan on U then Return", async () => {
      render();
      await waitForPlan();

      await userEvent.keyboard("u");
      await userEvent.keyboard("{Enter}");

      await waitFor(() => expect(useStore.getState().subscriptionSheet?.kind).toBe("plan"));
    });

    it("does nothing on Return while nothing is picked", async () => {
      render();
      await waitForPlan();

      await userEvent.keyboard("{Enter}");

      expect(mocked.reviewDecide).not.toHaveBeenCalled();
      expect(useStore.getState().subscriptionSheet).toBeNull();
    });

    it("decides a one-off on O then Return", async () => {
      render();
      await waitForPlan();

      await userEvent.keyboard("o");
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
      await userEvent.keyboard("{Enter}");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "subscription", null, "sub-1", false, null);
    });

    it("ignores the A, S and I keys", async () => {
      render();
      await waitForPlan();

      await userEvent.keyboard("asi");

      for (const name of ["Yes, new price (U)", "Yes, this once (O)", "No (N)"]) expect(radio(name).getAttribute("aria-checked")).toBe("false");
      expect(mocked.reviewDecide).not.toHaveBeenCalled();
      expect(mocked.subscriptionNewForm).not.toHaveBeenCalled();
    });

    describe("answered No", () => {
      beforeEach(() => {
        mocked.reviewQueue.mockResolvedValue(
          reviewQueue({ lines: [reviewLine({ planChanged: planChanged(), suggestion: "anv" })], subscriptions: [{ id: "sub-1", name: "Lumen AI", letter: "L", tone: 1 }] }),
        );
      });

      it("sends nothing and asks What is this line? with ANV, Subscription and Ignore", async () => {
        render();
        await waitForPlan();

        await choose("No (N)");
        await confirm("Not This Subscription");

        expect(await screen.findByRole("radiogroup", { name: "What is this line?" })).toBeTruthy();
        for (const name of ["ANV (A)", "Subscription (S)", "Ignore (I)"]) expect(radio(name)).toBeTruthy();
        expect(screen.queryByRole("radio", { name: "No (N)" })).toBeNull();
        expect(mocked.reviewDecide).not.toHaveBeenCalled();
        expect(mocked.subscriptionNewForm).not.toHaveBeenCalled();
      });

      it("picks nothing but the line's suggestion and shows the details of the ordinary line", async () => {
        render();
        await waitForPlan();

        await userEvent.keyboard("n");
        await userEvent.keyboard("{Enter}");

        await screen.findByRole("radiogroup", { name: "What is this line?" });
        expect(radio("ANV (A)").getAttribute("aria-checked")).toBe("true");
        expect(radio("Subscription (S)").getAttribute("aria-checked")).toBe("false");
        expect(radio("Ignore (I)").getAttribute("aria-checked")).toBe("false");
        expect(itemPicker()).toBeTruthy();
      });

      it("opens the New sheet from the line with Subscription", async () => {
        render();
        await waitForPlan();
        await choose("No (N)");
        await confirm("Not This Subscription");

        await choose("Subscription (S)");
        await confirm("Set Up Subscription…");

        await waitFor(() => expect(useStore.getState().subscriptionSheet?.kind).toBe("new"));
        expect(mocked.subscriptionNewForm).toHaveBeenCalledWith("line-1", null);
      });
    });
  });

  describe("moving between lines", () => {
    beforeEach(() => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [reviewLine(), reviewLine({ id: "line-2", title: "Example Cinema" })] }));
    });

    it("disables Previous on the first line", async () => {
      render();

      const previous = await screen.findByRole<HTMLButtonElement>("button", { name: "← Previous" });
      expect(previous.disabled).toBe(true);
    });

    it("skips to the next line and back to the previous one", async () => {
      render();

      await userEvent.click(await screen.findByRole("button", { name: "Skip →" }));
      expect(await screen.findByRole("heading", { name: "Example Cinema" })).toBeTruthy();
      expect(screen.getByText("2 lines need your decision")).toBeTruthy();

      await userEvent.click(screen.getByRole("button", { name: "← Previous" }));
      expect(await screen.findByRole("heading", { name: "Example Bookshop" })).toBeTruthy();
    });

    it("skips with the J key", async () => {
      render();
      await waitForLine();

      await userEvent.keyboard("j");

      expect(await screen.findByRole("heading", { name: "Example Cinema" })).toBeTruthy();
    });

    it("skips on J instead of moving the focus to a row of the window's list", async () => {
      renderWithQuery(withMenus(<PageInWindow />));
      await waitForLine();

      await userEvent.keyboard("j");

      expect(await screen.findByRole("heading", { name: "Example Cinema" })).toBeTruthy();
      expect(document.activeElement).not.toBe(screen.getByRole("button", { name: "Other row" }));
    });

    it("decides the line that is showing after a skip", async () => {
      render();
      await userEvent.click(await screen.findByRole("button", { name: "Skip →" }));
      await screen.findByRole("heading", { name: "Example Cinema" });

      await choose("Ignore (I)");
      await confirm("Ignore Line");

      expect(mocked.reviewDecide).toHaveBeenCalledWith("line-2", "ignore", null, null, false, null);
    });

    it("shows the line the route names", async () => {
      useStore.setState({ route: { page: "review", lineId: "line-2" } });

      render();

      expect(await screen.findByRole("heading", { name: "Example Cinema" })).toBeTruthy();
    });

    it("names the line shown in the route, and Skip and Previous replace it without a Back step", async () => {
      const visit = { route: HOME, filter: "", scroll: 0 };
      useStore.setState({ back: [visit] });
      render();
      await waitForLine();
      await waitFor(() => expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1" }));

      await userEvent.click(screen.getByRole("button", { name: "Skip →" }));
      await screen.findByRole("heading", { name: "Example Cinema" });
      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-2" });

      await userEvent.click(screen.getByRole("button", { name: "← Previous" }));
      await waitForLine();
      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1" });
      expect(useStore.getState().back).toEqual([visit]);
    });

    it("disables Skip when only one line is left", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue());

      render();

      const skip = await screen.findByRole<HTMLButtonElement>("button", { name: "Skip →" });
      expect(skip.disabled).toBe(true);
    });
  });

  describe("when no line is left", () => {
    beforeEach(() => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));
    });

    it("says that no line is waiting when the queue starts empty", async () => {
      render();

      expect(await screen.findByText("All reviewed")).toBeTruthy();
      expect(screen.getByText("No line is waiting for a decision.")).toBeTruthy();
    });

    it("counts the decisions and new rules made in this session", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue());
      render();
      await waitForLine();
      await choose("Ignore (I)");
      await userEvent.click(screen.getByRole("checkbox", { name: "Also decide every line containing EXAMPLEBOOKS this way" }));
      await confirm("Ignore Line");
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));

      await emitDataChanged(["decisions"]);

      expect(await screen.findByText("1 decided · 1 new rule")).toBeTruthy();
    });

    it("counts a decision without a rule as no new rules", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue());
      render();
      await waitForLine();
      await choose("Ignore (I)");
      await confirm("Ignore Line");
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [] }));

      await emitDataChanged(["decisions"]);

      expect(await screen.findByText("1 decided · 0 new rules")).toBeTruthy();
    });

    it("goes back to Accounts", async () => {
      render();

      await userEvent.click(await screen.findByRole("button", { name: "Back to Accounts" }));

      expect(useStore.getState().route).toEqual({ page: "statements" });
    });

    const openedFrom = (...pages: Route[]) => {
      useStore.setState({ route: HOME, back: [], forward: [] });
      for (const page of [...pages, { page: "review" } as const]) useStore.getState().navigate(page);
    };
    const backRoutes = () => useStore.getState().back.map((v) => v.route);

    it.each([
      ["Back to Accounts", { page: "statements" }],
      ["Back to Today", { page: "today" }],
    ] as const)("takes no Back step for %s when Review was opened from another page, so Back skips the empty Review", async (button, shown) => {
      openedFrom({ page: "subscriptions" });
      render();

      await userEvent.click(await screen.findByRole("button", { name: button }));

      expect(useStore.getState().route).toEqual(shown);
      expect(backRoutes()).toEqual([HOME, { page: "subscriptions" }]);
    });

    it.each([
      ["Back to Accounts", { page: "statements" }, [HOME]],
      ["Back to Today", { page: "today" }, []],
    ] as const)("goes Back for %s when Review was opened from there", async (button, shown, before) => {
      openedFrom(...(shown.page === "today" ? [] : [shown]));
      render();

      await userEvent.click(await screen.findByRole("button", { name: button }));

      expect(useStore.getState().route).toEqual(shown);
      expect(backRoutes()).toEqual(before);
    });

    it("goes back to Today", async () => {
      useStore.setState({ route: HOME });
      render();

      await userEvent.click(await screen.findByRole("button", { name: "Back to Today" }));

      expect(useStore.getState().route).toEqual({ page: "today" });
    });
  });

  describe("narrowed to one account", () => {
    const ACCOUNTS = [
      { id: "acc-1", name: "Private" },
      { id: "acc-2", name: "Business" },
    ];
    const accountPicker = () => screen.getByRole("button", { name: "Account" });

    it("asks for every account's lines when the route has no account", async () => {
      render();

      await waitForLine();
      expect(mocked.reviewQueue).toHaveBeenCalledWith(null, "", EMPTY_FILTER);
    });

    it("asks for the route's account only", async () => {
      useStore.setState({ route: { page: "review", accountId: "acc-2" } });

      render();

      await waitForLine();
      expect(mocked.reviewQueue).toHaveBeenCalledWith("acc-2", "", EMPTY_FILTER);
    });

    it("offers All Accounts and each account when there are two", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: ACCOUNTS }));

      render();

      await waitForLine();
      expect(popUpValue("Account")).toBe("All Accounts");
      expect(await popUpOptions(userEvent, "Account")).toEqual(["All Accounts", "Private", "Business"]);
    });

    it("shows the chosen account in the selector", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: ACCOUNTS }));
      useStore.setState({ route: { page: "review", accountId: "acc-2" } });

      render();

      await waitForLine();
      expect(popUpValue("Account")).toBe("Business");
    });

    it("replaces the route with the chosen account and no line when it is picked", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: ACCOUNTS }));
      render();
      await waitForLine();

      await choosePopUp(userEvent, "Account", "Business");

      await waitFor(() => expect(mocked.reviewQueue).toHaveBeenCalledWith("acc-2", "", EMPTY_FILTER));
      expect(useStore.getState().route).toMatchObject({ page: "review", accountId: "acc-2" });
    });

    it("drops the account from the route when All Accounts is picked", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: ACCOUNTS }));
      useStore.setState({ route: { page: "review", accountId: "acc-2", lineId: "line-1" } });
      render();
      await waitForLine();

      await choosePopUp(userEvent, "Account", "All Accounts");

      await waitFor(() => expect(mocked.reviewQueue).toHaveBeenLastCalledWith(null, "", EMPTY_FILTER));
      await waitForLine();
      await waitFor(() => expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1" }));
    });

    it("keeps the account in the route when a line is skipped and when going back", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: ACCOUNTS, lines: [reviewLine(), reviewLine({ id: "line-2", title: "Example Cinema" })] }));
      useStore.setState({ route: { page: "review", accountId: "acc-2" } });
      render();
      await waitForLine();

      await userEvent.click(screen.getByRole("button", { name: "Skip →" }));
      await screen.findByRole("heading", { name: "Example Cinema" });
      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-2", accountId: "acc-2" });

      await userEvent.click(screen.getByRole("button", { name: "← Previous" }));
      await waitForLine();
      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1", accountId: "acc-2" });
    });

    it("hides the selector with one account and no choice", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: [ACCOUNTS[0]] }));

      render();

      await waitForLine();
      expect(screen.queryByRole("button", { name: "Account" })).toBeNull();
    });

    it("keeps the selector with one account once it is chosen, so All Accounts stays reachable", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ accounts: [ACCOUNTS[0]] }));
      useStore.setState({ route: { page: "review", accountId: "acc-1" } });

      render();

      await waitForLine();
      expect(accountPicker()).toBeTruthy();
    });

    describe("when the account has nothing left", () => {
      beforeEach(() => {
        mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], accounts: ACCOUNTS, elsewhere: 3 }));
        useStore.setState({ route: { page: "review", accountId: "acc-2" } });
      });

      it("names the account in the title and offers Review All Accounts with the lines waiting elsewhere", async () => {
        render();

        expect(await screen.findByText("Business: all reviewed")).toBeTruthy();
        expect(screen.getByRole("button", { name: "Review All Accounts (3)" })).toBeTruthy();
      });

      it("returns to the unnarrowed review when Review All Accounts is clicked", async () => {
        mocked.reviewQueue.mockImplementation((accountId) => Promise.resolve(accountId === null ? reviewQueue({ accounts: ACCOUNTS }) : reviewQueue({ lines: [], accounts: ACCOUNTS, elsewhere: 3 })));
        render();

        await userEvent.click(await screen.findByRole("button", { name: "Review All Accounts (3)" }));

        await waitForLine();
        expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1" });
      });

      it("offers no Review All Accounts when nothing waits elsewhere", async () => {
        mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], accounts: ACCOUNTS, elsewhere: 0 }));

        render();

        expect(await screen.findByText("Business: all reviewed")).toBeTruthy();
        expect(screen.queryByRole("button", { name: /Review All Accounts/ })).toBeNull();
      });
    });

    it("keeps the plain title when every account is reviewed", async () => {
      mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], accounts: ACCOUNTS }));

      render();

      expect(await screen.findByText("All reviewed")).toBeTruthy();
    });
  });

  describe("narrowed to the filtered lines of the Account page", () => {
    const BATCH = { query: "market", lineFilter: { open: false, conditions: [{ field: "amount", op: "above", value: "10" }] } } as const;
    const TWO = () => reviewQueue({ lines: [reviewLine(), reviewLine({ id: "line-2", title: "Example Cinema" })] });
    const inBatch = (patch: Partial<Extract<Route, { page: "review" }>> = {}) => useStore.setState({ route: { page: "review", accountId: "acc-1", batch: { query: BATCH.query, lineFilter: { ...BATCH.lineFilter, conditions: [...BATCH.lineFilter.conditions] } }, ...patch } });

    it("asks for the batch's lines with its query and line filter", async () => {
      inBatch();

      render();

      await waitForLine();
      expect(mocked.reviewQueue).toHaveBeenCalledWith("acc-1", "market", BATCH.lineFilter);
    });

    it("counts the filtered lines that need a decision", async () => {
      mocked.reviewQueue.mockResolvedValue(TWO());
      inBatch();

      render();

      expect(await screen.findByText("2 filtered lines need your decision")).toBeTruthy();
    });

    it("says a single filtered line needs a decision in the singular", async () => {
      inBatch();

      render();

      expect(await screen.findByText("1 filtered line needs your decision")).toBeTruthy();
    });

    it("offers no Show All without a batch", async () => {
      render();

      await waitForLine();
      expect(screen.queryByRole("button", { name: "Show All" })).toBeNull();
    });

    it("drops the batch but keeps the line and account when Show All is clicked", async () => {
      mocked.reviewQueue.mockResolvedValue(TWO());
      inBatch({ lineId: "line-2" });
      render();
      await screen.findByText("2 filtered lines need your decision");

      await userEvent.click(screen.getByRole("button", { name: "Show All" }));

      expect(await screen.findByText("2 lines need your decision")).toBeTruthy();
      expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-2", accountId: "acc-1" });
      expect(useStore.getState().route).not.toHaveProperty("batch", expect.anything());
    });

    it("keeps the batch in the route when a line is skipped and when going back", async () => {
      mocked.reviewQueue.mockResolvedValue(TWO());
      inBatch();
      render();
      await waitForLine();

      await userEvent.click(screen.getByRole("button", { name: "Skip →" }));
      await screen.findByRole("heading", { name: "Example Cinema" });
      expect(useStore.getState().route).toMatchObject({ lineId: "line-2", batch: { query: "market" } });

      await userEvent.click(screen.getByRole("button", { name: "← Previous" }));
      await waitForLine();
      expect(useStore.getState().route).toMatchObject({ lineId: "line-1", batch: { query: "market" } });
    });

    describe("when no filtered line is left", () => {
      it("says the filtered lines are reviewed and offers Review the Rest with the lines waiting elsewhere", async () => {
        mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], elsewhere: 4 }));
        inBatch();

        render();

        expect(await screen.findByText("All filtered lines reviewed")).toBeTruthy();
        expect(screen.getByRole("button", { name: "Review the Rest (4)" })).toBeTruthy();
        expect(screen.queryByRole("button", { name: /Review All Accounts/ })).toBeNull();
      });

      it("reviews the rest without the batch when Review the Rest is clicked", async () => {
        mocked.reviewQueue.mockImplementation((_account, query) => Promise.resolve(query === "" ? reviewQueue() : reviewQueue({ lines: [], elsewhere: 1 })));
        inBatch();
        render();

        await userEvent.click(await screen.findByRole("button", { name: "Review the Rest (1)" }));

        await waitForLine();
        expect(useStore.getState().route).toEqual({ page: "review", lineId: "line-1" });
      });

      it("offers no Review the Rest when nothing waits elsewhere", async () => {
        mocked.reviewQueue.mockResolvedValue(reviewQueue({ lines: [], elsewhere: 0 }));
        inBatch();

        render();

        expect(await screen.findByText("All filtered lines reviewed")).toBeTruthy();
        expect(screen.queryByRole("button", { name: /Review the Rest/ })).toBeNull();
      });
    });
  });
});

import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";
import { screen, waitFor } from "@testing-library/react";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { reviewLine } from "../test/review";
import { planForm, subscriptionDetail, subscriptionForm } from "../test/subscriptions";
import { changePlan, deleteSubscription, editSubscription, endSubscription, newSubscription, newSubscriptionFrom, resumeSubscription } from "./flow";

const mocked = vi.mocked(api, true);

const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const sheet = () => useStore.getState().subscriptionSheet;
const question = async () => {
  await waitFor(() => expect(openQuestion()).not.toBeNull());
  return openQuestion()!;
};

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ subscriptionSheet: null });
  mountConfirmHost();
});

describe("newSubscription", () => {
  it("opens the New sheet with the empty form Rust makes, and no bank line", async () => {
    const form = subscriptionForm({ name: "", amount: "", matchText: "" });
    mocked.subscriptionNewForm.mockResolvedValue(form);

    newSubscription();

    await vi.waitFor(() => expect(sheet()).toEqual({ kind: "new", form }));
    expect(sheet()).toHaveProperty("source", undefined);
    expect(mocked.subscriptionNewForm).toHaveBeenCalledWith(null, null);
  });

  it("shows an error toast and opens no sheet when Rust cannot make the form", async () => {
    mocked.subscriptionNewForm.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    newSubscription();

    await vi.waitFor(() => expect(toasts()).toEqual([["error", "Disk full"]]));
    expect(sheet()).toBeNull();
  });
});

describe("newSubscriptionFrom", () => {
  it("opens the New sheet with the form Rust prefilled and the line it came from", async () => {
    const line = reviewLine({ id: "line-9" });
    const form = subscriptionForm({ name: "Example Bookshop", matchText: "EXAMPLEBOOKS" });
    mocked.subscriptionNewForm.mockResolvedValue(form);

    newSubscriptionFrom(line);

    await vi.waitFor(() => expect(sheet()).toEqual({ kind: "new", form, source: line }));
    expect(mocked.subscriptionNewForm).toHaveBeenCalledWith("line-9", null);
  });

  it("asks Rust to match on the selected text when one was given", async () => {
    mocked.subscriptionNewForm.mockResolvedValue(subscriptionForm());

    newSubscriptionFrom(reviewLine({ id: "line-9" }), "CONTRACT 4711");

    await vi.waitFor(() => expect(sheet()).not.toBeNull());
    expect(mocked.subscriptionNewForm).toHaveBeenCalledWith("line-9", "CONTRACT 4711");
  });

  it("shows an error toast and opens no sheet when the line cannot be read", async () => {
    mocked.subscriptionNewForm.mockRejectedValue({ kind: "not_found", message: "Line not found", code: null });

    newSubscriptionFrom(reviewLine());

    await vi.waitFor(() => expect(toasts()).toEqual([["error", "Line not found"]]));
    expect(sheet()).toBeNull();
  });
});

describe("editSubscription", () => {
  it("opens the Edit sheet with the subscription's form", () => {
    const detail = subscriptionDetail({ id: "sub-4", form: subscriptionForm({ name: "Stream Plus" }) });

    editSubscription(detail);

    expect(sheet()).toEqual({ kind: "edit", id: "sub-4", form: detail.form });
  });
});

describe("changePlan", () => {
  const detail = () => subscriptionDetail({ id: "sub-4", name: "Stream Plus", currentPlan: "Basic · €8.00 monthly" });

  it("opens Change Plan with the form Rust made for the subscription", async () => {
    const form = planForm({ amount: "8.00", interval: "yearly", start: "2026-11-15" });
    mocked.subscriptionPlanForm.mockResolvedValue(form);

    changePlan(detail());

    await vi.waitFor(() => expect(sheet()).toEqual({ kind: "plan", id: "sub-4", name: "Stream Plus", currentPlan: "Basic · €8.00 monthly", form }));
    expect(sheet()).toHaveProperty("source", undefined);
    expect(mocked.subscriptionPlanForm).toHaveBeenCalledWith("sub-4", null);
  });

  it("asks Rust for the form of the bank line it was opened from and keeps that line", async () => {
    const line = reviewLine({ id: "line-2" });
    const form = planForm({ amount: "25.00", currency: "USD", start: "2026-11-10" });
    mocked.subscriptionPlanForm.mockResolvedValue(form);

    changePlan(detail(), line);

    await vi.waitFor(() => expect(sheet()).toMatchObject({ kind: "plan", source: line, form }));
    expect(mocked.subscriptionPlanForm).toHaveBeenCalledWith("sub-4", "line-2");
  });

  it("shows an error toast and opens no sheet when Rust cannot make the form", async () => {
    mocked.subscriptionPlanForm.mockRejectedValue({ kind: "not_found", message: "Subscription not found", code: null });

    changePlan(detail());

    await vi.waitFor(() => expect(toasts()).toEqual([["error", "Subscription not found"]]));
    expect(sheet()).toBeNull();
  });
});

describe("endSubscription", () => {
  async function answer(confirmed: boolean, name = "Lumen AI") {
    const done = endSubscription("sub-1", name);
    await question();
    answerQuestion(confirmed);
    await done;
  }

  it("asks first, naming the subscription", async () => {
    const done = endSubscription("sub-1", "Lumen AI");

    expect(await question()).toMatchObject({ title: "End Lumen AI?", action: "End Subscription" });
    answerQuestion(false);
    await done;
  });

  it("ends it, leaving the day to Rust, and offers Undo once confirmed", async () => {
    mocked.subscriptionSetEnded.mockResolvedValue("End Lumen AI");

    await answer(true);

    expect(mocked.subscriptionSetEnded).toHaveBeenCalledWith("sub-1", true);
    await vi.waitFor(() => expect(toasts()).toEqual([["success", "End Lumen AI"]]));
    expect(shownToasts()[0].action?.label).toBe("Undo");
  });

  it("changes nothing when cancelled", async () => {
    await answer(false);

    expect(mocked.subscriptionSetEnded).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
  });

  it("keeps the question open with Rust's message and no toast when ending is refused", async () => {
    mocked.subscriptionSetEnded.mockRejectedValue({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null });
    const done = endSubscription("sub-1", "Lumen AI");
    await question();

    answerQuestion(true);

    expect(await screen.findByText("Tax year 2026 is closed")).toBeTruthy();
    expect(openQuestion()).not.toBeNull();
    expect(toasts()).toEqual([]);
    answerQuestion(false);
    await done;
  });
});

describe("resumeSubscription", () => {
  it("sends ended as false and offers Undo", async () => {
    mocked.subscriptionSetEnded.mockResolvedValue("Resume Lumen AI");

    resumeSubscription("sub-1");

    expect(mocked.subscriptionSetEnded).toHaveBeenCalledWith("sub-1", false);
    await vi.waitFor(() => expect(toasts()).toEqual([["success", "Resume Lumen AI"]]));
  });

  it("shows an error toast when it fails", async () => {
    mocked.subscriptionSetEnded.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    resumeSubscription("sub-1");

    await vi.waitFor(() => expect(toasts()).toEqual([["error", "Disk full"]]));
  });
});

describe("deleteSubscription", () => {
  function ask(name = "Lumen AI") {
    const result = deleteSubscription("sub-1", name);
    return {
      result,
      answer: async (confirmed: boolean) => {
        await question();
        answerQuestion(confirmed);
      },
    };
  }

  it("asks first, naming the subscription", async () => {
    const { result, answer } = ask();

    expect(await question()).toMatchObject({ title: "Delete Lumen AI?", action: "Delete" });
    await answer(false);
    await result;
  });

  it("deletes it, offers Undo and returns true once confirmed", async () => {
    mocked.subscriptionDelete.mockResolvedValue("Delete Lumen AI");
    const { result, answer } = ask();

    await answer(true);

    expect(await result).toBe(true);
    expect(mocked.subscriptionDelete).toHaveBeenCalledWith("sub-1");
    expect(toasts()).toEqual([["success", "Delete Lumen AI"]]);
  });

  it("returns false and deletes nothing when cancelled", async () => {
    const { result, answer } = ask();

    await answer(false);

    expect(await result).toBe(false);
    expect(mocked.subscriptionDelete).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
  });

  it("keeps the question open with Rust's message and no toast when deleting is refused, and returns false on Cancel", async () => {
    mocked.subscriptionDelete.mockRejectedValue({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null });
    const { result, answer } = ask();

    await answer(true);

    expect(await screen.findByText("Tax year 2026 is closed")).toBeTruthy();
    expect(openQuestion()).not.toBeNull();
    expect(toasts()).toEqual([]);
    answerQuestion(false);
    expect(await result).toBe(false);
  });
});

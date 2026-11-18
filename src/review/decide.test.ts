import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { ACTIONS } from "../test/review";
import { decideError, decideLine, missingFor } from "./decide";

const mocked = vi.mocked(api, true);

const anv = ACTIONS.find((a) => a.action === "anv");
const subscription = ACTIONS.find((a) => a.action === "subscription");
const ignore = ACTIONS.find((a) => a.action === "ignore");
const NONE = { itemKey: null, subscriptionId: null };

beforeEach(() => {
  vi.clearAllMocks();
});

describe("missingFor", () => {
  it("gives Rust's message for ANV while no item is picked", () => {
    expect(missingFor(anv, NONE)).toBe("Choose the item it counts as");
  });

  it("gives nothing for ANV once an item is picked", () => {
    expect(missingFor(anv, { itemKey: "kz-169", subscriptionId: null })).toBeUndefined();
  });

  it("looks at the item for ANV and ignores a subscription that was picked", () => {
    expect(missingFor(anv, { itemKey: null, subscriptionId: "sub-1" })).toBe("Choose the item it counts as");
  });

  it("gives Rust's message for a charge while no subscription is picked, and nothing once it is", () => {
    expect(missingFor(subscription, NONE)).toBe("Choose the subscription it belongs to");
    expect(missingFor(subscription, { itemKey: "kz-169", subscriptionId: "sub-1" })).toBeUndefined();
  });

  it("gives nothing for an action that needs no pick", () => {
    expect(missingFor(ignore, NONE)).toBeUndefined();
  });

  it("gives nothing before Rust's actions are known", () => {
    expect(missingFor(undefined, NONE)).toBeUndefined();
  });
});

describe("decideLine", () => {
  it("sends the decision to Rust and resolves to the label of the change", async () => {
    mocked.reviewDecide.mockResolvedValue("ANV: Example Bookshop");

    const label = await decideLine({ lineId: "line-1", action: "anv", itemKey: "kz-720", subscriptionId: null, always: true, term: "4711" });

    expect(label).toBe("ANV: Example Bookshop");
    expect(mocked.reviewDecide).toHaveBeenCalledWith("line-1", "anv", "kz-720", null, true, "4711");
  });

  it("rejects with what Rust refused", async () => {
    mocked.reviewDecide.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    await expect(decideLine({ lineId: "line-1", action: "ignore", itemKey: null, subscriptionId: null, always: false, term: null })).rejects.toMatchObject({ message: "Disk full" });
  });
});

describe("decideError", () => {
  it("gives the message and path of the field Rust refused", () => {
    const refused = { kind: "invalid_input", message: "Invalid input", code: null, field: { path: "review.item", message: "Choose the item it counts as" } };

    expect(decideError(refused)).toEqual({ message: "Choose the item it counts as", field: "review.item" });
  });

  it("gives the plain message and no field for any other error", () => {
    expect(decideError({ kind: "io", message: "Disk full", code: null })).toEqual({ message: "Disk full", field: null });
  });
});

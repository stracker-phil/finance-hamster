import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { continueNextYear, runStep, unlock } from "./lifecycle";

const mocked = vi.mocked(api, true);
const toasts = () => useStore.getState().toasts.map((t) => [t.kind, t.message]);

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [], confirmation: null });
  mocked.documentStep.mockResolvedValue("Finished Demo Cloud Ltd");
});

describe("runStep", () => {
  it("sends the step and toasts the label it returns", async () => {
    await runStep("doc-1", { kind: "exclude", reason: "Duplicate" });

    expect(mocked.documentStep).toHaveBeenCalledWith("doc-1", { kind: "exclude", reason: "Duplicate" });
    expect(toasts()).toEqual([["success", "Finished Demo Cloud Ltd"]]);
  });

  it("toasts the error message when the step fails", async () => {
    mocked.documentStep.mockRejectedValue({ kind: "invalid_input", message: "Missing a payment date", code: null });

    await runStep("doc-1", { kind: "finish" });

    expect(toasts()).toEqual([["error", "Missing a payment date"]]);
  });
});

describe("unlock", () => {
  it("asks first and unlocks once confirmed", async () => {
    const done = unlock("doc-1");

    expect(useStore.getState().confirmation?.title).toBe("Unlock this document?");
    expect(mocked.documentStep).not.toHaveBeenCalled();
    useStore.getState().confirmation?.answer(true);
    await done;

    expect(mocked.documentStep).toHaveBeenCalledWith("doc-1", { kind: "unlock" });
  });

  it("does nothing when the question is cancelled", async () => {
    const done = unlock("doc-1");

    useStore.getState().confirmation?.answer(false);
    await done;

    expect(mocked.documentStep).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
  });
});

describe("continueNextYear", () => {
  it("asks about the year first, then continues and toasts once confirmed", async () => {
    const done = continueNextYear("doc-1", 2027);

    expect(useStore.getState().confirmation?.title).toBe("Continue this invoice in 2027?");
    expect(useStore.getState().confirmation?.action).toBe("Continue in 2027");
    expect(useStore.getState().confirmation?.safe).toBe(true);
    expect(mocked.documentContinue).not.toHaveBeenCalled();
    useStore.getState().confirmation?.answer(true);
    await done;

    expect(mocked.documentContinue).toHaveBeenCalledWith("doc-1");
    expect(toasts()).toEqual([["success", "Continue Demo Cloud Ltd invoice in 2027"]]);
  });

  it("opens the new document once confirmed", async () => {
    const done = continueNextYear("doc-1", 2027);

    useStore.getState().confirmation?.answer(true);
    await done;

    expect(useStore.getState().route).toMatchObject({ page: "document", documentId: "doc-2027", year: null });
  });

  it("does nothing when the question is cancelled", async () => {
    const before = useStore.getState().route;
    const done = continueNextYear("doc-1", 2027);

    useStore.getState().confirmation?.answer(false);
    await done;

    expect(mocked.documentContinue).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
    expect(useStore.getState().route).toEqual(before);
  });

  it("toasts the error and stays put when continuing fails", async () => {
    mocked.documentContinue.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    const before = useStore.getState().route;
    const done = continueNextYear("doc-1", 2027);

    useStore.getState().confirmation?.answer(true);
    await done;

    expect(toasts()).toEqual([["error", "Disk full"]]);
    expect(useStore.getState().route).toEqual(before);
  });
});

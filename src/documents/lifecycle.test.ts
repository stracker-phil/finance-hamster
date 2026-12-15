import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";
import { screen, waitFor } from "@testing-library/react";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useStore } from "../state/store";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { continueNextYear, runStep, unlock } from "./lifecycle";

const mocked = vi.mocked(api, true);
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const question = async () => {
  await waitFor(() => expect(openQuestion()).not.toBeNull());
  return openQuestion()!;
};

beforeEach(() => {
  vi.clearAllMocks();
  mocked.documentStep.mockResolvedValue("Finished Demo Cloud Ltd");
  mountConfirmHost();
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

    expect((await question()).title).toBe("Unlock this document?");
    expect(mocked.documentStep).not.toHaveBeenCalled();
    answerQuestion(true);
    await done;

    expect(mocked.documentStep).toHaveBeenCalledWith("doc-1", { kind: "unlock" });
  });

  it("does nothing when the question is cancelled", async () => {
    const done = unlock("doc-1");

    await question();
    answerQuestion(false);
    await done;

    expect(mocked.documentStep).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
  });

  it("keeps the question open with Rust's message and no toast when unlocking is refused", async () => {
    mocked.documentStep.mockRejectedValue({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null });
    const done = unlock("doc-1");

    await question();
    answerQuestion(true);

    expect(await screen.findByText("Tax year 2026 is closed")).toBeTruthy();
    expect(openQuestion()).not.toBeNull();
    expect(toasts()).toEqual([]);
    answerQuestion(false);
    await done;
  });
});

describe("continueNextYear", () => {
  it("asks about the year first, then continues and toasts once confirmed", async () => {
    const done = continueNextYear("doc-1", 2027);

    expect(await question()).toMatchObject({ title: "Continue this invoice in 2027?", action: "Continue in 2027", safe: true });
    expect(mocked.documentContinue).not.toHaveBeenCalled();
    answerQuestion(true);
    await done;

    expect(mocked.documentContinue).toHaveBeenCalledWith("doc-1");
    expect(toasts()).toEqual([["success", "Continue Demo Cloud Ltd invoice in 2027"]]);
  });

  it("opens the new document once confirmed", async () => {
    const done = continueNextYear("doc-1", 2027);

    await question();
    answerQuestion(true);
    await done;

    expect(useStore.getState().route).toMatchObject({ page: "document", documentId: "doc-2027", year: null });
  });

  it("does nothing when the question is cancelled", async () => {
    const before = useStore.getState().route;
    const done = continueNextYear("doc-1", 2027);

    await question();
    answerQuestion(false);
    await done;

    expect(mocked.documentContinue).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
    expect(useStore.getState().route).toEqual(before);
  });

  it("keeps the question open with Rust's message, without a toast or navigation, when continuing fails", async () => {
    mocked.documentContinue.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    const before = useStore.getState().route;
    const done = continueNextYear("doc-1", 2027);

    await question();
    answerQuestion(true);

    expect(await screen.findByText("Disk full")).toBeTruthy();
    expect(openQuestion()).not.toBeNull();
    expect(toasts()).toEqual([]);
    expect(useStore.getState().route).toEqual(before);
    answerQuestion(false);
    await done;
  });
});

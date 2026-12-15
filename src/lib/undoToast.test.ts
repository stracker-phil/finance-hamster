import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setUsageRecorder, shownToasts, type UsageEvent } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { setLanguage } from "../i18n";
import { showError, undoChange, undoToast } from "./undoToast";

const mocked = vi.mocked(api, true);

const toasts = () => shownToasts().map((t) => [t.kind, t.message]);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("showError", () => {
  it("shows the message of an app error as an error toast", () => {
    showError({ kind: "io", message: "Disk full", code: null });

    expect(toasts()).toEqual([["error", "Disk full"]]);
  });

  it("shows a thrown Error's message", () => {
    showError(new Error("Something broke"));

    expect(toasts()).toEqual([["error", "Something broke"]]);
  });

  it("shows a plain string as it is", () => {
    showError("Nope");

    expect(toasts()).toEqual([["error", "Nope"]]);
  });

  it("puts the label before the message", () => {
    showError({ kind: "io", message: "Disk full", code: null }, "Could not save");

    expect(toasts()).toEqual([["error", "Could not save: Disk full"]]);
  });

  it("logs the error's kind and never its message", () => {
    showError({ kind: "io", message: "Disk full", code: null }, "Could not save");

    expect(mocked.logFrontendError).toHaveBeenCalledWith("Error toast (io)");
    expect(mocked.logFrontendError).not.toHaveBeenCalledWith(expect.stringContaining("Disk full"));
  });

  describe("in the usage log", () => {
    const recorded: UsageEvent[] = [];

    beforeEach(() => {
      recorded.length = 0;
      setUsageRecorder((event) => void recorded.push(event));
    });

    afterEach(() => setUsageRecorder(null));

    it("records the error's kind and never its message", () => {
      showError({ kind: "io", message: "Disk full", code: null }, "Could not save");

      expect(recorded).toEqual([{ event: "error", kind: "io" }]);
      expect(JSON.stringify(recorded)).not.toContain("Disk full");
      expect(JSON.stringify(recorded)).not.toContain("Could not save");
    });
  });

  it("still shows the toast when writing the log fails", () => {
    mocked.logFrontendError.mockRejectedValue({ kind: "io", message: "Log unavailable", code: null });

    showError({ kind: "io", message: "Disk full", code: null });

    expect(toasts()).toEqual([["error", "Disk full"]]);
  });
});

describe("undoChange", () => {
  it.each([
    ["undo", "Deleted Sample Books", "Undid Deleted Sample Books", "Nothing to undo"],
    ["redo", "Deleted Sample Books", "Redid Deleted Sample Books", "Nothing to redo"],
  ] as const)("%s says what it did, or that there is nothing to %s", async (which, label, done, none) => {
    mocked[which].mockResolvedValueOnce(label);
    undoChange(which);
    await vi.waitFor(() => expect(toasts()).toEqual([["success", done]]));

    mocked[which].mockResolvedValueOnce(null);
    undoChange(which);
    await vi.waitFor(() => expect(toasts()).toContainEqual(["info", none]));
  });

  it("shows an error toast when it fails", async () => {
    mocked.redo.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    undoChange("redo");

    await vi.waitFor(() => expect(toasts()).toEqual([["error", "Disk full"]]));
  });
});

describe("undoToast", () => {
  it("says what changed in a success toast with an Undo action", () => {
    undoToast("Deleted Sample Books");

    expect(toasts()).toEqual([["success", "Deleted Sample Books"]]);
    expect(shownToasts()[0].action?.label).toBe("Undo");
  });

  it("undoes the change and says what was undone when Undo is run", async () => {
    mocked.undo.mockResolvedValue("Deleted Sample Books");
    undoToast("Deleted Sample Books");

    shownToasts()[0].action!.run();

    await vi.waitFor(() => expect(toasts()).toContainEqual(["success", "Undid Deleted Sample Books"]));
    expect(mocked.undo).toHaveBeenCalled();
  });

  it("says there was nothing to undo in an info toast when no change is left", async () => {
    mocked.undo.mockResolvedValue(null);
    undoToast("Deleted Sample Books");

    shownToasts()[0].action!.run();

    await vi.waitFor(() => expect(toasts()).toContainEqual(["info", "Nothing to undo"]));
  });

  it("shows an error toast when undoing fails", async () => {
    mocked.undo.mockRejectedValue({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null });
    undoToast("Deleted Sample Books");

    shownToasts()[0].action!.run();

    await vi.waitFor(() => expect(toasts()).toContainEqual(["error", "Tax year 2026 is closed"]));
  });

  describe("in German", () => {
    beforeEach(() => setLanguage("de"));

    it("offers the action as Widerrufen", () => {
      undoToast("Beleg gelöscht");

      expect(shownToasts()[0].action?.label).toBe("Widerrufen");
    });

    it("says what was undone in German when the action is run", async () => {
      mocked.undo.mockResolvedValue("Beleg gelöscht");
      undoToast("Beleg gelöscht");

      shownToasts()[0].action!.run();

      await vi.waitFor(() => expect(toasts()).toContainEqual(["success", "Widerrufen: Beleg gelöscht"]));
    });
  });
});

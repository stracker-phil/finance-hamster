import { act, render, screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { documentView } from "../test/documents";
import { DocumentState } from "./DocumentState";

const mocked = vi.mocked(api, true);

const renderState = (patch: Parameters<typeof documentView>[0] = {}) => render(<DocumentState doc={documentView(patch)} />);
const finish = () => screen.getByRole<HTMLButtonElement>("button", { name: "Mark Finished" });

beforeEach(() => {
  vi.clearAllMocks();
  mocked.documentStep.mockResolvedValue("Finished Demo Cloud Ltd");
});

describe("DocumentState", () => {
  describe("a draft", () => {
    it("says every required fact is set and offers Mark Finished", () => {
      renderState({ missing: [] });

      expect(screen.getByText("Every required fact is set")).toBeTruthy();
      expect(finish().disabled).toBe(false);
      expect(screen.queryByRole("status")).toBeNull();
    });

    it("finishes the draft and toasts the result", async () => {
      renderState();

      await userEvent.click(finish());

      expect(mocked.documentStep).toHaveBeenCalledWith("doc-1", { kind: "finish" });
      await waitFor(() => expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["success", "Finished Demo Cloud Ltd"]]));
    });

    it("lists the missing facts and disables Mark Finished, naming what to set first", async () => {
      renderState({ missing: ["payment date", "vendor"] });

      expect(screen.getByText("Missing: payment date, vendor")).toBeTruthy();
      expect(finish().disabled).toBe(true);
      expect(finish().getAttribute("title")).toBe("Set the payment date, vendor first");
      await userEvent.click(finish());
      expect(mocked.documentStep).not.toHaveBeenCalled();
    });
  });

  describe("a finished document", () => {
    beforeEach(() => {
      renderState({ state: "finished", finishedOn: "12 Nov 2026" });
      mountConfirmHost();
    });

    it("says it is locked since its day and offers Unlock… instead of Mark Finished", () => {
      expect(screen.getByRole("status").textContent).toContain("Finished on 12 Nov 2026. Details are locked");
      expect(screen.getByRole("button", { name: "Unlock…" })).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Mark Finished" })).toBeNull();
    });

    it("unlocks only after the owner confirms", async () => {
      await userEvent.click(screen.getByRole("button", { name: "Unlock…" }));
      await waitFor(() => expect(openQuestion()?.title).toBe("Unlock this document?"));
      expect(mocked.documentStep).not.toHaveBeenCalled();

      answerQuestion(true);

      await waitFor(() => expect(mocked.documentStep).toHaveBeenCalledWith("doc-1", { kind: "unlock" }));
    });

    it("stays locked when the owner cancels", async () => {
      await userEvent.click(screen.getByRole("button", { name: "Unlock…" }));

      await waitFor(() => expect(openQuestion()).not.toBeNull());
      answerQuestion(false);

      await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
      expect(mocked.documentStep).not.toHaveBeenCalled();
    });
  });

  describe("an excluded document", () => {
    it("says when and why it was excluded and restores on Restore", async () => {
      renderState({ state: "excluded", excludedOn: "2 Nov 2026", excludeReason: "Duplicate" });

      expect(screen.getByRole("status").textContent).toContain("Excluded on 2 Nov 2026: Duplicate.");
      expect(screen.queryByRole("button", { name: "Mark Finished" })).toBeNull();
      await userEvent.click(screen.getByRole("button", { name: "Restore" }));

      expect(mocked.documentStep).toHaveBeenCalledWith("doc-1", { kind: "restore" });
    });

    it("leaves out the reason when there is none", () => {
      renderState({ state: "excluded", excludedOn: "2 Nov 2026", excludeReason: null });

      expect(screen.getByRole("status").textContent).toContain("Excluded on 2 Nov 2026. It counts nowhere");
    });
  });
});

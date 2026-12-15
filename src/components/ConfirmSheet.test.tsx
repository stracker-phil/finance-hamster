import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { act } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { setLanguage } from "../i18n";
import { PdfCoversProbe } from "../test/PdfCoversProbe";
import { ConfirmHost, ConfirmSheet, confirm } from "./ConfirmSheet";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
});

function ask() {
  let answer!: Promise<boolean>;
  act(() => {
    answer = confirm({ title: "Delete subscription?", text: "It can be undone.", action: "Delete" });
  });
  return answer;
}

/** A call Rust rejects: with an `AppError` object, not an `Error`. */
// eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
const rejected = (error: unknown) => Promise.reject<never>(error);

const scrimOf =() => screen.getByRole("alertdialog").parentElement!;

describe("ConfirmHost", () => {
  it("shows nothing while no question is asked", () => {
    render(<ConfirmHost />);

    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("shows the question as an alert dialog with its title, text and action", () => {
    render(<ConfirmHost />);

    void ask();

    expect(screen.getByRole("alertdialog", { name: "Delete subscription?" })).toBeTruthy();
    expect(screen.getByText("It can be undone.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Delete" })).toBeTruthy();
  });

  it("resolves false on Cancel and closes", async () => {
    render(<ConfirmHost />);
    const answer = ask();

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(await answer).toBe(false);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("resolves true on the action button", async () => {
    render(<ConfirmHost />);
    const answer = ask();

    await userEvent.click(screen.getByRole("button", { name: "Delete" }));

    expect(await answer).toBe(true);
  });

  it("resolves false on Escape", async () => {
    render(<ConfirmHost />);
    const answer = ask();

    await userEvent.keyboard("{Escape}");

    expect(await answer).toBe(false);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("stays open and unanswered when the scrim is pressed", async () => {
    render(<ConfirmHost />);
    const answer = ask();
    const settled = vi.fn();
    void answer.then(settled);

    await userEvent.pointer({ keys: "[MouseLeft>]", target: scrimOf() });

    expect(screen.getByRole("alertdialog", { name: "Delete subscription?" })).toBeTruthy();
    expect(settled).not.toHaveBeenCalled();
  });

  describe("with a run action", () => {
    const askWith = (run: () => Promise<unknown>) => {
      let answer!: Promise<boolean>;
      act(() => {
        answer = confirm({ title: "Delete subscription?", text: "It can be undone.", action: "Delete", run });
      });
      return answer;
    };

    it("runs the action on confirm, closes and resolves true once it succeeded", async () => {
      const run = vi.fn().mockResolvedValue("done");
      render(<ConfirmHost />);
      const answer = askWith(run);

      await userEvent.click(screen.getByRole("button", { name: "Delete" }));

      expect(await answer).toBe(true);
      expect(run).toHaveBeenCalled();
      await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    });

    it("stays open while the action is still running", async () => {
      let finish!: () => void;
      const answer = askWith(() => new Promise<void>((resolve) => (finish = resolve)));
      const settled = vi.fn();
      void answer.then(settled);
      render(<ConfirmHost />);

      await userEvent.click(screen.getByRole("button", { name: "Delete" }));

      expect(screen.getByRole("alertdialog", { name: "Delete subscription?" })).toBeTruthy();
      expect(settled).not.toHaveBeenCalled();
      finish();
      expect(await answer).toBe(true);
    });

    it("shows Rust's message and stays open, unresolved, when the action is refused", async () => {
      render(<ConfirmHost />);
      const answer = askWith(() => rejected({ kind: "invalid_input", message: "Tax year 2026 is closed", code: null }));
      const settled = vi.fn();
      void answer.then(settled);

      await userEvent.click(screen.getByRole("button", { name: "Delete" }));

      expect(await within(screen.getByRole("alertdialog")).findByText("Tax year 2026 is closed")).toBeTruthy();
      expect(settled).not.toHaveBeenCalled();
    });

    it("resolves false on Cancel after a refused action", async () => {
      render(<ConfirmHost />);
      const answer = askWith(() => rejected({ kind: "io", message: "Disk full", code: null }));
      await userEvent.click(screen.getByRole("button", { name: "Delete" }));
      await screen.findByText("Disk full");

      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

      expect(await answer).toBe(false);
      expect(screen.queryByRole("alertdialog")).toBeNull();
    });
  });

  it("labels Cancel in German", () => {
    setLanguage("de");
    render(<ConfirmHost />);

    void ask();

    expect(screen.getByRole("button", { name: "Abbrechen" })).toBeTruthy();
  });

  it("hides the PDF preview while the question is open and sends the uncovered state once answered", async () => {
    render(
      <>
        <PdfCoversProbe />
        <ConfirmHost />
      </>,
    );
    const answer = ask();
    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: true, holes: [], clickThrough: false }));

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await answer;

    await waitFor(() => expect(mocked.pdfViewCover).toHaveBeenLastCalledWith({ hidden: false, holes: [], clickThrough: false }));
  });
});

describe("ConfirmSheet", () => {
  const renderSheet = () => {
    const onCancel = vi.fn();
    const onConfirm = vi.fn();
    render(<ConfirmSheet title="Discard changes?" text="They are lost." action="Discard" onCancel={onCancel} onConfirm={onConfirm} />);
    return { onCancel, onConfirm };
  };

  it("calls onCancel on Cancel and onConfirm on the action", async () => {
    const { onCancel, onConfirm } = renderSheet();

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
    expect(onConfirm).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole("button", { name: "Discard" }));
    expect(onConfirm).toHaveBeenCalled();
  });

  it("ignores a press on the scrim", async () => {
    const { onCancel, onConfirm } = renderSheet();

    await userEvent.pointer({ keys: "[MouseLeft>]", target: scrimOf() });

    expect(onCancel).not.toHaveBeenCalled();
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("labels Cancel in German", () => {
    setLanguage("de");

    renderSheet();

    expect(screen.getByRole("button", { name: "Abbrechen" })).toBeTruthy();
  });
});

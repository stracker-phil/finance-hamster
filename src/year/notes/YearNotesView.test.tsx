import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { useStore } from "../../state/store";
import { renderWithQuery } from "../../test/renderWithQuery";
import { YearNotesView } from "./YearNotesView";

const mocked = vi.mocked(api, true);

const editor = () => screen.findByRole("textbox", { name: "Notes on 2026" });

/** jsdom has no layout; CodeMirror measures text through Range rects. */
const original = { getClientRects: Range.prototype.getClientRects, getBoundingClientRect: Range.prototype.getBoundingClientRect };

beforeAll(() => {
  const empty = { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, width: 0, height: 0, toJSON: () => ({}) } as DOMRect;
  Range.prototype.getClientRects = () => ({ length: 0, item: () => null, [Symbol.iterator]: [][Symbol.iterator] });
  Range.prototype.getBoundingClientRect = () => empty;
});

afterAll(() => {
  Range.prototype.getClientRects = original.getClientRects;
  Range.prototype.getBoundingClientRect = original.getBoundingClientRect;
});

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ toasts: [] });
  mocked.yearNotes.mockResolvedValue({ text: "", closed: false, archived: false });
  mocked.yearNotesSave.mockResolvedValue(null);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("YearNotesView", () => {
  describe("open year", () => {
    it("shows an editor labelled with the year, holding the saved notes", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "Ask about the home office rules", closed: false, archived: false });
      renderWithQuery(<YearNotesView year={2026} />);

      expect((await editor()).textContent).toContain("Ask about the home office rules");
      expect(mocked.yearNotes).toHaveBeenCalledWith(2026);
    });

    it("lists the editor shortcuts in one line under the editor", async () => {
      renderWithQuery(<YearNotesView year={2026} />);

      expect(await screen.findByText("Bold ⌘B · Italic ⌘I · Underline ⌘U · Todo ⌘L · Heading ## · List -")).toBeTruthy();
    });

    it("saves the text 800 ms after typing stops", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderWithQuery(<YearNotesView year={2026} />);
      await userEvent.click(await editor());

      await userEvent.type(await editor(), "Receipts to find");

      expect(mocked.yearNotesSave).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(800);
      expect(mocked.yearNotesSave).toHaveBeenCalledWith(2026, "Receipts to find");
    });

    it("saves when the editor loses focus, without waiting", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderWithQuery(
        <>
          <YearNotesView year={2026} />
          <button type="button">Elsewhere</button>
        </>,
      );
      await userEvent.click(await editor());
      await userEvent.type(await editor(), "Quick thought");

      await userEvent.click(screen.getByRole("button", { name: "Elsewhere" }));

      expect(mocked.yearNotesSave).toHaveBeenCalledWith(2026, "Quick thought");
    });

    it("saves nothing when the text is unchanged on blur", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "Same", closed: false, archived: false });
      renderWithQuery(
        <>
          <YearNotesView year={2026} />
          <button type="button">Elsewhere</button>
        </>,
      );
      await userEvent.click(await editor());

      await userEvent.click(screen.getByRole("button", { name: "Elsewhere" }));

      expect(mocked.yearNotesSave).not.toHaveBeenCalled();
    });

    it("shows a failed save as an error toast", async () => {
      mocked.yearNotesSave.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderWithQuery(
        <>
          <YearNotesView year={2026} />
          <button type="button">Elsewhere</button>
        </>,
      );
      await userEvent.click(await editor());
      await userEvent.type(await editor(), "Draft");

      await userEvent.click(screen.getByRole("button", { name: "Elsewhere" }));

      await vi.waitFor(() => expect(useStore.getState().toasts).toMatchObject([{ kind: "error", message: "Disk full" }]));
    });
  });

  describe("closed year", () => {
    it("shows the kept notes as a read-only PDF preview when the closing archived them", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "", closed: true, archived: true });
      renderWithQuery(<YearNotesView year={2026} />);

      expect(await screen.findByText("Closed, read-only: the notes as kept when the year was closed.")).toBeTruthy();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(screen.queryByText(/Bold ⌘B/)).toBeNull();
      await vi.waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith({ kind: "year_notes", id: "2026" }, expect.anything()));
    });

    it("says no notes were kept when the closing archived none", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "", closed: true, archived: false });
      renderWithQuery(<YearNotesView year={2026} />);

      expect(await screen.findByText("No notes were kept when this year was closed.")).toBeTruthy();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(mocked.pdfViewShow).not.toHaveBeenCalled();
    });
  });
});

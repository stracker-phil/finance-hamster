import { screen } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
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

    it("saves a single edit once, 800 ms after it", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderWithQuery(<YearNotesView year={2026} />);
      await userEvent.click(await editor());
      await userEvent.type(await editor(), "x");

      await vi.advanceTimersByTimeAsync(700);
      expect(mocked.yearNotesSave).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(100);
      await vi.advanceTimersByTimeAsync(6000);

      expect(mocked.yearNotesSave.mock.calls).toEqual([[2026, "x"]]);
    });

    it("saves the text typed so far every 5 s while typing never pauses for 800 ms", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderWithQuery(<YearNotesView year={2026} />);
      await userEvent.click(await editor());
      const typed = "abcdefghijklmn";
      const typeEvery500ms = async (chars: string) => {
        for (const char of chars) {
          await userEvent.type(await editor(), `{End}${char}`);
          await vi.advanceTimersByTimeAsync(500);
        }
      };

      await typeEvery500ms(typed.slice(0, 6));
      expect(mocked.yearNotesSave).not.toHaveBeenCalled();
      await typeEvery500ms(typed.slice(6));

      expect(mocked.yearNotesSave).toHaveBeenCalled();
      const saved = mocked.yearNotesSave.mock.calls[0][1];
      expect(saved).toMatch(/^abcdef/);
      expect(typed.startsWith(saved)).toBe(true);
      expect(saved).not.toBe(typed);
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

    it("saves a waiting draft when the view closes within the pause", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const { unmount } = renderWithQuery(<YearNotesView year={2026} />);
      await userEvent.click(await editor());
      await userEvent.type(await editor(), "Unsaved thought");
      expect(mocked.yearNotesSave).not.toHaveBeenCalled();

      unmount();

      await vi.waitFor(() => expect(mocked.yearNotesSave).toHaveBeenCalledWith(2026, "Unsaved thought"));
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

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Disk full" }]));
    });
  });

  describe("cover break", () => {
    const label = "Above: export cover · Below: last pages";
    const markedLines = () => Array.from(document.querySelectorAll(`.cm-line[data-label="${label}"]`));
    const open = async (text: string) => {
      mocked.yearNotes.mockResolvedValue({ text, closed: false, archived: false });
      renderWithQuery(<YearNotesView year={2026} />);
      await editor();
    };

    it("labels the line holding the horizontal rule as the split between cover and last pages", async () => {
      await open("Cover text\n\n---\n\nLast pages text");

      const marked = markedLines();
      expect(marked).toHaveLength(1);
      expect(marked[0].textContent).toBe("---");
    });

    it("labels only the first of two rules", async () => {
      await open("Cover\n\n---\n\nMiddle\n\n***\n\nEnd");

      const marked = markedLines();
      expect(marked).toHaveLength(1);
      expect(marked[0].textContent).toBe("---");
    });

    it("labels no line when the notes hold no rule", async () => {
      await open("Just a note\n\nAnother paragraph");

      expect(markedLines()).toHaveLength(0);
    });

    it("does not label the underline of a setext heading", async () => {
      await open("Title\n---\n\nBody");

      expect(markedLines()).toHaveLength(0);
    });

    it("labels a rule typed after the notes were opened without one", async () => {
      await open("Cover");
      await userEvent.click(await editor());

      await userEvent.type(await editor(), "{Enter}{Enter}---{Enter}Rest");

      await vi.waitFor(() => expect(markedLines()).toHaveLength(1));
    });
  });

  describe("closed year", () => {
    it("shows the kept notes as a read-only PDF preview when the closing archived them", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "", closed: true, archived: true });
      renderWithQuery(<YearNotesView year={2026} />);

      expect(await screen.findByText("Closed, read-only: the notes as kept when the year was closed.")).toBeTruthy();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(screen.queryByText(/Bold ⌘B/)).toBeNull();
      await vi.waitFor(() => expect(mocked.pdfViewPrepare).toHaveBeenCalledWith({ kind: "year_notes", id: "2026" }));
    });

    it("says no notes were kept when the closing archived none", async () => {
      mocked.yearNotes.mockResolvedValue({ text: "", closed: true, archived: false });
      renderWithQuery(<YearNotesView year={2026} />);

      expect(await screen.findByText("No notes were kept when this year was closed.")).toBeTruthy();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(mocked.pdfViewPrepare).not.toHaveBeenCalled();
    });
  });
});

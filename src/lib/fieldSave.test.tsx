import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SavedInput } from "../components/SavedInput";
import { useStore } from "../state/store";
import { FieldError, NoteField, useFieldSave } from "./fieldSave";

const fieldError = (path: string, message: string) => ({ kind: "invalid_input", message: `${path}: ${message}`, code: null, field: { path, message } });

function Form({ send, shown, onNote = () => {} }: { send: (change: string) => Promise<string | null>; shown: string[]; onNote?: (text: string) => void }) {
  const { errors, save } = useFieldSave(send, shown);
  return (
    <div>
      <SavedInput id="title" aria-label="Title" value="" onSave={save} />
      <FieldError message={errors["demo.title"]} />
      <NoteField value="" label="Note" onSave={onNote} />
    </div>
  );
}

const toasts = () => useStore.getState().toasts;
const typeTitle = async (text: string) => {
  await userEvent.type(screen.getByLabelText("Title"), `${text}{Enter}`);
};

beforeEach(() => {
  useStore.setState({ toasts: [] });
});

describe("useFieldSave", () => {
  it("says what changed with an Undo button when the save returns a label", async () => {
    render(<Form send={vi.fn().mockResolvedValue("Rename Demo Lease")} shown={["demo.title"]} />);

    await typeTitle("x");

    await waitFor(() => expect(toasts()).toHaveLength(1));
    expect(toasts()[0]).toMatchObject({ kind: "success", message: "Rename Demo Lease", action: { label: "Undo" } });
  });

  it("shows no toast when the save returns no label", async () => {
    const send = vi.fn().mockResolvedValue(null);
    render(<Form send={send} shown={["demo.title"]} />);

    await typeTitle("x");

    await waitFor(() => expect(send).toHaveBeenCalledWith("x"));
    expect(toasts()).toEqual([]);
  });

  describe("an error", () => {
    it("for a field the form shows appears under that field and keeps the typed text, with no toast", async () => {
      render(<Form send={vi.fn().mockRejectedValue(fieldError("demo.title", "A title is needed"))} shown={["demo.title"]} />);

      await typeTitle("abc");

      expect((await screen.findByRole("alert")).textContent).toBe("A title is needed");
      expect(screen.getByLabelText<HTMLInputElement>("Title").value).toBe("abc");
      expect(toasts()).toEqual([]);
    });

    it("for a field the form does not show is a toast", async () => {
      render(<Form send={vi.fn().mockRejectedValue(fieldError("demo.other", "Not allowed"))} shown={["demo.title"]} />);

      await typeTitle("abc");

      await waitFor(() => expect(toasts()).toHaveLength(1));
      expect(toasts()[0]).toMatchObject({ kind: "error", message: "demo.other: Not allowed" });
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("that names no field is a toast", async () => {
      render(<Form send={vi.fn().mockRejectedValue({ kind: "io", message: "Disk full", code: null })} shown={["demo.title"]} />);

      await typeTitle("abc");

      await waitFor(() => expect(toasts().map((t) => [t.kind, t.message])).toEqual([["error", "Disk full"]]));
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("goes away once a later save succeeds", async () => {
      const send = vi.fn().mockRejectedValueOnce(fieldError("demo.title", "A title is needed")).mockResolvedValue(null);
      render(<Form send={send} shown={["demo.title"]} />);
      await typeTitle("abc");
      await screen.findByRole("alert");

      await typeTitle("d");

      await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    });
  });
});

describe("NoteField", () => {
  describe("height", () => {
    const LINE = 20;

    beforeEach(() => {
      Object.defineProperty(HTMLTextAreaElement.prototype, "scrollHeight", {
        configurable: true,
        get(this: HTMLTextAreaElement) {
          return this.value.split("\n").length * LINE;
        },
      });
    });

    afterEach(() => {
      delete (HTMLTextAreaElement.prototype as { scrollHeight?: number }).scrollHeight;
    });

    it("fits the text it starts with", () => {
      render(<NoteField value={"One\nTwo\nThree"} label="Note" onSave={() => {}} />);

      expect(screen.getByRole("textbox", { name: "Note" }).style.height).toBe("60px");
    });

    it("grows and shrinks with the lines typed", async () => {
      render(<NoteField value="" label="Note" onSave={() => {}} />);
      const note = screen.getByRole("textbox", { name: "Note" });
      expect(note.style.height).toBe("20px");

      await userEvent.type(note, "One{Enter}Two{Enter}Three");
      expect(note.style.height).toBe("60px");

      await userEvent.clear(note);
      expect(note.style.height).toBe("20px");
    });
  });

  it("saves the text when it is left", async () => {
    const onNote = vi.fn();
    render(<Form send={vi.fn()} shown={[]} onNote={onNote} />);

    await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "Original in the folder");
    expect(onNote).not.toHaveBeenCalled();
    await userEvent.tab();

    expect(onNote).toHaveBeenCalledWith("Original in the folder");
  });

  it("saves nothing when it is left unchanged", async () => {
    const onNote = vi.fn();
    render(<Form send={vi.fn()} shown={[]} onNote={onNote} />);

    await userEvent.click(screen.getByRole("textbox", { name: "Note" }));
    await userEvent.tab();

    expect(onNote).not.toHaveBeenCalled();
  });
});

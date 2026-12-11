import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { openMenu } from "@burrow/ui";
import { useStore } from "../state/store";
import { isTypingTarget, keysCovered, optionKeyTitles, useOptionDigits, usePageKeys } from "./pageKeys";

function Page({ keys }: { keys: Record<string, () => void> }) {
  usePageKeys(keys);
  return <input aria-label="Note" />;
}

describe("usePageKeys", () => {
  it("runs the action of a pressed single key", async () => {
    const approve = vi.fn();
    render(<Page keys={{ a: approve }} />);

    await userEvent.keyboard("a");

    expect(approve).toHaveBeenCalled();
  });

  it("matches a mapped key whatever its case", async () => {
    const approve = vi.fn();
    render(<Page keys={{ a: approve }} />);

    await userEvent.keyboard("A");

    expect(approve).toHaveBeenCalled();
  });

  it("ignores keys nobody mapped", async () => {
    const approve = vi.fn();
    render(<Page keys={{ a: approve }} />);

    await userEvent.keyboard("b");

    expect(approve).not.toHaveBeenCalled();
  });

  it.each(["{Meta>}a{/Meta}", "{Control>}a{/Control}", "{Alt>}a{/Alt}"])("leaves %s to the menu bar", async (keys) => {
    const approve = vi.fn();
    render(<Page keys={{ a: approve }} />);

    await userEvent.keyboard(keys);

    expect(approve).not.toHaveBeenCalled();
  });

  it("ignores keys typed into a field", async () => {
    const approve = vi.fn();
    render(<Page keys={{ a: approve }} />);

    await userEvent.type(screen.getByRole("textbox", { name: "Note" }), "a");

    expect(approve).not.toHaveBeenCalled();
  });

  it("ignores keys while a sheet is open over the page", async () => {
    const approve = vi.fn();
    render(
      <>
        <Page keys={{ a: approve }} />
        <div className="overlay" />
      </>,
    );

    await userEvent.keyboard("a");

    expect(approve).not.toHaveBeenCalled();
  });

  it("uses the keys of the latest render", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const { rerender } = render(<Page keys={{ a: first }} />);
    rerender(<Page keys={{ a: second }} />);

    await userEvent.keyboard("a");

    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalled();
  });

  it("ignores the auto-repeat of a held key but answers a fresh press", () => {
    const approve = vi.fn();
    render(<Page keys={{ a: approve }} />);

    fireEvent.keyDown(document.body, { key: "a", repeat: true });
    expect(approve).not.toHaveBeenCalled();

    fireEvent.keyDown(document.body, { key: "a" });
    expect(approve).toHaveBeenCalled();
  });

  it("stops listening on unmount", async () => {
    const approve = vi.fn();
    const { unmount } = render(<Page keys={{ a: approve }} />);
    unmount();

    await userEvent.keyboard("a");

    expect(approve).not.toHaveBeenCalled();
  });
});

describe("usePageKeys on Enter and Space", () => {
  function ConfirmPage({ keys, onPress }: { keys: Record<string, () => void>; onPress: () => void }) {
    usePageKeys(keys);
    return <button onClick={onPress}>Approve</button>;
  }

  it.each([
    ["Enter", "{Enter}", "Enter"],
    ["Space", " ", " "],
  ])("leaves %s on a focused button to the button's own click", async (_name, keys, mapped) => {
    const action = vi.fn();
    const press = vi.fn();
    render(<ConfirmPage keys={{ [mapped]: action }} onPress={press} />);
    screen.getByRole("button", { name: "Approve" }).focus();

    await userEvent.keyboard(keys);

    expect(press).toHaveBeenCalled();
    expect(action).not.toHaveBeenCalled();
  });

  it.each([
    ["Enter", "{Enter}", "Enter"],
    ["Space", " ", " "],
  ])("runs the action of %s when no control is focused", async (_name, keys, mapped) => {
    const action = vi.fn();
    render(<ConfirmPage keys={{ [mapped]: action }} onPress={() => {}} />);

    await userEvent.keyboard(keys);

    expect(action).toHaveBeenCalled();
  });
});

describe("keysCovered", () => {
  beforeEach(() => {
    useStore.setState({ paletteOpen: false });
  });

  it("is false with nothing over the page", () => {
    expect(keysCovered()).toBe(false);
  });

  it("is true with a sheet open", () => {
    const overlay = document.body.appendChild(document.createElement("div"));
    overlay.className = "overlay";

    expect(keysCovered()).toBe(true);

    overlay.remove();
  });

  it("is true with a menu open", () => {
    openMenu([{ text: "Row" }], { x: 0, y: 0 });

    expect(keysCovered()).toBe(true);
  });

  it("is true with the palette open", () => {
    useStore.setState({ paletteOpen: true });

    expect(keysCovered()).toBe(true);
  });
});

describe("useOptionDigits", () => {
  function Digits({ count = 3, choose, active }: { count?: number; choose: (index: number) => void; active?: boolean }) {
    useOptionDigits(count, choose, active);
    return <input aria-label="Note" />;
  }

  beforeEach(() => {
    useStore.setState({ paletteOpen: false });
  });

  it.each([
    ["{Alt>}1{/Alt}", 0],
    ["{Alt>}3{/Alt}", 2],
  ])("chooses the option at the position %s names", async (keys, index) => {
    const choose = vi.fn();
    render(<Digits choose={choose} />);

    await userEvent.keyboard(keys);

    expect(choose).toHaveBeenCalledWith(index);
  });

  it("ignores a digit beyond the last option", async () => {
    const choose = vi.fn();
    render(<Digits count={2} choose={choose} />);

    await userEvent.keyboard("{Alt>}3{/Alt}{Alt>}9{/Alt}");

    expect(choose).not.toHaveBeenCalled();
  });

  it("ignores a digit without ⌥", async () => {
    const choose = vi.fn();
    render(<Digits choose={choose} />);

    await userEvent.keyboard("1");

    expect(choose).not.toHaveBeenCalled();
  });

  it("ignores ⌥0", async () => {
    const choose = vi.fn();
    render(<Digits choose={choose} />);

    await userEvent.keyboard("{Alt>}0{/Alt}");

    expect(choose).not.toHaveBeenCalled();
  });

  it("ignores digits typed into a field", async () => {
    const choose = vi.fn();
    render(<Digits choose={choose} />);
    screen.getByRole("textbox", { name: "Note" }).focus();

    await userEvent.keyboard("{Alt>}1{/Alt}");

    expect(choose).not.toHaveBeenCalled();
  });

  it("ignores digits while a sheet is open", async () => {
    const choose = vi.fn();
    render(
      <>
        <Digits choose={choose} />
        <div className="overlay" />
      </>,
    );

    await userEvent.keyboard("{Alt>}1{/Alt}");

    expect(choose).not.toHaveBeenCalled();
  });

  it("ignores the auto-repeat of a held ⌥ digit but answers a fresh press", () => {
    const choose = vi.fn();
    render(<Digits choose={choose} />);

    fireEvent.keyDown(document.body, { key: "1", code: "Digit1", altKey: true, repeat: true });
    expect(choose).not.toHaveBeenCalled();

    fireEvent.keyDown(document.body, { key: "1", code: "Digit1", altKey: true });
    expect(choose).toHaveBeenCalledWith(0);
  });

  it("ignores digits while inactive", async () => {
    const choose = vi.fn();
    render(<Digits choose={choose} active={false} />);

    await userEvent.keyboard("{Alt>}1{/Alt}");

    expect(choose).not.toHaveBeenCalled();
  });

  it("uses the choose of the latest render", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const { rerender } = render(<Digits choose={first} />);
    rerender(<Digits choose={second} />);

    await userEvent.keyboard("{Alt>}2{/Alt}");

    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledWith(1);
  });
});

describe("optionKeyTitles", () => {
  it("names each option's label with the ⌥ digit of its position", () => {
    expect(optionKeyTitles(["a", "b", "c"], { a: "Alpha", b: "Beta", c: "Gamma" })).toEqual({ a: "Alpha (⌥1)", b: "Beta (⌥2)", c: "Gamma (⌥3)" });
  });
});

describe("isTypingTarget", () => {
  it.each(["input", "textarea", "select"])("is true for a %s", (tag) => {
    expect(isTypingTarget(document.createElement(tag))).toBe(true);
  });

  it("is true for editable content", () => {
    const div = document.createElement("div");
    Object.defineProperty(div, "isContentEditable", { value: true });

    expect(isTypingTarget(div)).toBe(true);
  });

  it("is false for a button and for no target", () => {
    expect(isTypingTarget(document.createElement("button"))).toBe(false);
    expect(isTypingTarget(null)).toBe(false);
  });
});

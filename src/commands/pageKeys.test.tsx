import { render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { installPageKeys, type PageCommand } from "@burrow/ui";
import { optionKeyTitles, OPTION_KEYS_LABEL, useOptionDigits, usePageKeys } from "./pageKeys";

beforeEach(() => installPageKeys());

function Page({ commands }: { commands: PageCommand[] }) {
  usePageKeys(commands);
  return <input aria-label="Note" />;
}

const command = (run: () => void, defaultBinding = "A"): PageCommand => ({ id: "page:approve", title: "Approve", defaultBinding, run });

describe("usePageKeys", () => {
  it.each(["a", "A"])("runs the command bound to a pressed single key on %s", async (key) => {
    const approve = vi.fn();
    render(<Page commands={[command(approve)]} />);

    await userEvent.keyboard(key);

    expect(approve).toHaveBeenCalled();
  });

  it("ignores keys nobody bound", async () => {
    const approve = vi.fn();
    render(<Page commands={[command(approve)]} />);

    await userEvent.keyboard("b");

    expect(approve).not.toHaveBeenCalled();
  });

  it("uses the commands of the latest render", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const { rerender } = render(<Page commands={[command(first)]} />);
    rerender(<Page commands={[command(second)]} />);

    await userEvent.keyboard("a");

    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalled();
  });

  it("stops answering its keys on unmount", async () => {
    const approve = vi.fn();
    const { unmount } = render(<Page commands={[command(approve)]} />);
    unmount();

    await userEvent.keyboard("a");

    expect(approve).not.toHaveBeenCalled();
  });
});

describe("useOptionDigits", () => {
  function Digits({ count = 3, choose, active }: { count?: number; choose: (index: number) => void; active?: boolean }) {
    useOptionDigits(count, choose, active);
    return null;
  }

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

  it.each([["1"], ["{Alt>}0{/Alt}"]])("ignores %s", async (keys) => {
    const choose = vi.fn();
    render(<Digits choose={choose} />);

    await userEvent.keyboard(keys);

    expect(choose).not.toHaveBeenCalled();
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

describe("OPTION_KEYS_LABEL", () => {
  it("spans ⌥1 to ⌥9", () => {
    expect(OPTION_KEYS_LABEL).toBe("⌥1–⌥9");
  });
});

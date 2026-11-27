import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { useOneAtATime } from "./oneAtATime";

function Probe({ write }: { write: () => Promise<unknown> }) {
  const once = useOneAtATime();
  return <button onClick={() => once(write)}>Run</button>;
}

/** A write that stays pending until `settle` is called. */
function pendingWrite() {
  let settle!: () => void;
  const write = vi.fn(() => new Promise<void>((resolve) => (settle = resolve)));
  return { write, settle: () => act(async () => settle()) };
}

const run = () => userEvent.click(screen.getByRole("button", { name: "Run" }));

describe("useOneAtATime", () => {
  it("starts no second write while one is pending", async () => {
    const { write } = pendingWrite();
    render(<Probe write={write} />);

    await run();
    await run();

    expect(write.mock.calls).toHaveLength(1);
  });

  it("runs the next write once the pending one resolved", async () => {
    const { write, settle } = pendingWrite();
    render(<Probe write={write} />);
    await run();
    await settle();

    await run();

    expect(write.mock.calls).toHaveLength(2);
  });

  it("runs the next write once the pending one failed and its failure was handled", async () => {
    let fail!: (reason: Error) => void;
    const write = vi.fn(() => new Promise<void>((_resolve, reject) => (fail = reject)).catch(() => {}));
    render(<Probe write={write} />);
    await run();
    await act(async () => fail(new Error("Disk full")));

    await run();

    expect(write.mock.calls).toHaveLength(2);
  });
});

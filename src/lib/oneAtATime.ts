import { useRef } from "react";

/** Runs one write at a time: while one is under way, a second click or key press starts nothing, so an op is
 *  never sent twice. Returns the function that runs `write` unless one still runs. */
export function useOneAtATime() {
  const running = useRef(false);
  return (write: () => Promise<unknown>) => {
    if (running.current) return;
    running.current = true;
    const done = () => {
      running.current = false;
    };
    // A write shows its own failure; here it only ends.
    void write().then(done, done);
  };
}

import { QueryClientProvider } from "@tanstack/react-query";
import { renderHook } from "@testing-library/react";
import { createElement, type ReactNode } from "react";
import { useCommandHandlers } from "../commands/pageCommands";
import { createQueryClient } from "../queries/queryClient";

/** Mounts the window's command handlers, as `Window` does, so Burrow's `runPageCommand` and Rust's `run_command`
 *  find the page commands. */
export function mountCommandHandlers() {
  const client = createQueryClient();
  renderHook(() => useCommandHandlers(), { wrapper: ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client }, children) });
}

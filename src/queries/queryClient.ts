import type { QueryClient } from "@tanstack/react-query";
import { createQueryClient as createBurrowClient } from "@burrow/ui/query";
import { toAppError } from "../api";
import { useStore } from "../state/store";

/** Burrow's client: data changes only when Rust says so (an event, see `useEvents`). A failed read shows Rust's
 *  message as an error toast, after its query's `meta.failure` label if it has one, unless the page shows the
 *  failure itself (`meta: { quiet: true }`). */
export const createQueryClient = (): QueryClient =>
  createBurrowClient({
    onError: (error, query) => {
      const message = toAppError(error).message;
      const failure = query.meta?.failure;
      useStore.getState().showToast("error", failure ? `${failure}: ${message}` : message);
    },
  });

/** The page's one client; tests make a fresh one with `createQueryClient`. */
export const queryClient = createQueryClient();

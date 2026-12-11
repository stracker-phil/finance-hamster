import { QueryClientProvider, useQuery } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useStore } from "../state/store";
import { createQueryClient } from "./queryClient";

const failing = vi.fn().mockRejectedValue({ kind: "io", message: "Disk full", code: null });

function Probe({ meta }: { meta: Record<string, unknown> }) {
  const { isError } = useQuery({ queryKey: ["probe"], queryFn: failing, meta });
  return <p>{isError ? "Failed" : "Loading"}</p>;
}

const renderProbe = (meta: Record<string, unknown>) =>
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Probe meta={meta} />
    </QueryClientProvider>,
  );

beforeEach(() => {
  useStore.setState({ toasts: [] });
});

describe("createQueryClient", () => {
  it("toasts the message of a failed read", async () => {
    renderProbe({});

    await screen.findByText("Failed");
    expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["error", "Disk full"]]);
  });

  it("toasts the message after the failure label of the query", async () => {
    renderProbe({ failure: "Could not load the accounts" });

    await screen.findByText("Failed");
    expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["error", "Could not load the accounts: Disk full"]]);
  });

  it("shows no toast for a failed read whose page shows the failure itself", async () => {
    renderProbe({ quiet: true });

    await screen.findByText("Failed");
    expect(useStore.getState().toasts).toEqual([]);
  });
});

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { EmptyPage } from "./EmptyPage";

describe("EmptyPage", () => {
  it("shows its title and text", () => {
    render(<EmptyPage title="No statements yet" text="Import a statement to begin." />);

    expect(screen.getByText("No statements yet")).toBeTruthy();
    expect(screen.getByText("Import a statement to begin.")).toBeTruthy();
  });

  it("shows its icon and its children as actions", () => {
    render(
      <EmptyPage title="All reviewed" text="Nothing waits." icon={<span>✓</span>}>
        <button>Back to Today</button>
      </EmptyPage>,
    );

    expect(screen.getByText("✓")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Back to Today" })).toBeTruthy();
  });
});

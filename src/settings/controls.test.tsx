import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Switch } from "./controls";

describe("Switch", () => {
  it("reports the new value when clicked", async () => {
    const onChange = vi.fn();
    render(<Switch label="Option" checked={false} onChange={onChange} />);

    await userEvent.click(screen.getByRole("switch", { name: "Option" }));

    expect(onChange).toHaveBeenCalledWith(true);
  });

  it("is disabled and ignores clicks with disabled", async () => {
    const onChange = vi.fn();
    render(<Switch label="Option" checked disabled onChange={onChange} />);
    const toggle = screen.getByRole("switch", { name: "Option" });

    await userEvent.click(toggle);

    expect(toggle).toBeDisabled();
    expect(toggle).toBeChecked();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("is enabled by default", () => {
    render(<Switch label="Option" checked onChange={() => {}} />);

    expect(screen.getByRole("switch", { name: "Option" })).toBeEnabled();
  });
});

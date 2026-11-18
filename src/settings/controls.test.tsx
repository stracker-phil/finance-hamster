import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { Segmented } from "./controls";

const options = [
  { value: "a", label: "Alpha" },
  { value: "b", label: "Beta" },
];

function Picker({ optionKeys }: { optionKeys?: boolean }) {
  const [value, setValue] = useState("a");
  return <Segmented label="Pick" options={options} value={value} onChange={setValue} optionKeys={optionKeys} />;
}

const pressed = () => screen.getAllByRole("button").filter((b) => b.getAttribute("aria-pressed") === "true").map((b) => b.textContent);

describe("Segmented", () => {
  it("shows the key of each segment in its tooltip with optionKeys", () => {
    render(<Segmented label="Pick" options={options} value="a" onChange={() => {}} optionKeys />);

    expect(screen.getAllByRole("button").map((b) => b.title)).toEqual(["Alpha (⌥1)", "Beta (⌥2)"]);
  });

  it("shows no tooltip without optionKeys", () => {
    render(<Segmented label="Pick" options={options} value="a" onChange={() => {}} />);

    expect(screen.getAllByRole("button").map((b) => b.title)).toEqual(["", ""]);
  });

  it("picks the nth option on ⌥n like a click on it does", async () => {
    render(<Picker optionKeys />);

    await userEvent.keyboard("{Alt>}2{/Alt}");
    expect(pressed()).toEqual(["Beta"]);

    await userEvent.keyboard("{Alt>}1{/Alt}");
    expect(pressed()).toEqual(["Alpha"]);
  });

  it("ignores ⌥n beyond the last option", async () => {
    render(<Picker optionKeys />);

    await userEvent.keyboard("{Alt>}9{/Alt}");

    expect(pressed()).toEqual(["Alpha"]);
  });

  it("ignores ⌥n without optionKeys", async () => {
    render(<Picker />);

    await userEvent.keyboard("{Alt>}2{/Alt}");

    expect(pressed()).toEqual(["Alpha"]);
  });
});

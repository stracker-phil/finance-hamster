import { describe, expect, it } from "vitest";
import { segmentsOf } from "./segments";

describe("segmentsOf", () => {
  it("lists the values as options in order and the labels by value", () => {
    const { options, labels } = segmentsOf([
      { value: "monthly", label: "Monthly" },
      { value: "yearly", label: "Yearly" },
      { value: "weekly", label: "Weekly" },
    ]);

    expect(options).toEqual(["monthly", "yearly", "weekly"]);
    expect(labels).toEqual({ monthly: "Monthly", yearly: "Yearly", weekly: "Weekly" });
  });

  it("gives nothing for no choices", () => {
    expect(segmentsOf([])).toEqual({ options: [], labels: {} });
  });
});

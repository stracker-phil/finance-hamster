import { describe, expect, it } from "vitest";
import { accountTone } from "./accountTone";

describe("accountTone", () => {
  it.each([
    [0, "acct-0"],
    [5, "acct-5"],
    [8, "acct-8"],
  ])("names the color class of the tone %i Rust picked, without wrapping it", (tone, name) => {
    expect(accountTone(tone)).toBe(name);
  });
});

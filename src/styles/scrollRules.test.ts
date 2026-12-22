/// <reference types="node" />
import { resolve } from "node:path";
import { readSources, scrollRuleProblemsIn } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const stylesheets = readSources(resolve(process.cwd(), "src", "styles"), { extensions: [".css"] });

describe("stylesheet scroll rules", () => {
  it("reads several stylesheets", () => {
    expect(stylesheets.length).toBeGreaterThan(5);
  });

  it("break none of Burrow's scroll rules", () => {
    expect(scrollRuleProblemsIn(stylesheets)).toEqual([]);
  });
});

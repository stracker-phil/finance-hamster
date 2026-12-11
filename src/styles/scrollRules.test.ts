/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { scrollRuleProblems } from "@burrow/ui";
import { describe, expect, it } from "vitest";

// Read from disk: Vitest blanks every CSS module unless CSS processing is on.
const stylesDir = resolve(process.cwd(), "src", "styles");

const stylesheets: [string, string][] = readdirSync(stylesDir, { recursive: true, encoding: "utf8" })
  .filter((rel: string) => rel.endsWith(".css"))
  .map((rel: string): [string, string] => [rel, readFileSync(join(stylesDir, rel), "utf8")]);

describe("stylesheet scroll rules", () => {
  it("reads several stylesheets", () => {
    expect(stylesheets.length).toBeGreaterThan(5);
  });

  it.each(stylesheets)("%s breaks none of Burrow's scroll rules", (file, css) => {
    expect(scrollRuleProblems(css, file)).toEqual([]);
  });
});

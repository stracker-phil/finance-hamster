/// <reference types="node" />
import { join, resolve, sep } from "node:path";
import { colorLiteralProblems, paletteProblems, readSources } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const srcDir = resolve(process.cwd(), "src");
const palettesDir = join(srcDir, "styles", "palettes") + sep;

const all = readSources(srcDir);
const paletteFiles = all.filter(({ path }) => path.startsWith(palettesDir) && path.endsWith(".css"));
const scanned = all.filter(({ path }) => !path.startsWith(palettesDir) && !/\.test\.tsx?$/.test(path) && !path.endsWith("types.gen.ts"));

const stripComments = (text: string) => text.replace(/\/\*[\s\S]*?\*\//g, "");

const NAMED =
  /\b(?:white|black|red|green|blue|gray|grey|orange|yellow|purple|pink|silver|navy|teal|lime|maroon|olive|aqua|fuchsia|brown|gold|cyan|magenta|indigo|violet)\b/i;

/** Named colors in declaration values; selectors, strings and `var(--x-red)` names are left out. */
function namedColors(css: string): string[] {
  const text = stripComments(css)
    .replace(/var\([^)]*\)/g, "")
    .replace(/(["'])(?:(?!\1).)*\1/g, "");
  return [...text.matchAll(/[\w-]+\s*:\s*([^;{}]+)[;}]/g)].map((m) => m[1]).filter((value) => NAMED.test(value));
}

describe("color literals", () => {
  it("live only in the palette files", () => {
    expect(colorLiteralProblems(scanned)).toEqual([]);
  });

  it("no stylesheet names a color in a declaration", () => {
    const offenders = scanned.filter(({ path }) => path.endsWith(".css")).flatMap(({ path, text }) => namedColors(text).map((value) => `${path}: ${value}`));
    expect(offenders).toEqual([]);
  });

  it("scan sees the stylesheets", () => {
    expect(scanned.filter(({ path }) => path.endsWith(".css")).length).toBeGreaterThan(1);
    expect(scanned.length).toBeGreaterThan(10);
  });

  it.each(["background: white;", "border: 1px solid Red }"])("the named-color scan flags %s", (css) => {
    expect(namedColors(css)).toHaveLength(1);
  });

  it.each(["background: transparent; color: currentColor", "color: var(--pill-red-text);", ':root[data-accent="red"] { --accent: var(--accent-hue-red); }'])(
    "the named-color scan lets %s through",
    (css) => {
      expect(namedColors(css)).toEqual([]);
    },
  );
});

describe("palette files", () => {
  it("include the light and the dark palette", () => {
    const names = paletteFiles.map(({ path }) => path.slice(palettesDir.length));
    expect(names).toEqual(expect.arrayContaining(["light.css", "dark.css"]));
  });

  it("all define the same custom properties, every token of Burrow's palette contract and every accent hue token", () => {
    expect(paletteProblems(paletteFiles)).toEqual([]);
  });

  it.each([
    ["light.css", ':root, [data-scheme="light"]'],
    ["dark.css", '[data-scheme="dark"]'],
  ])("%s scopes its tokens to the selector %s", (file, selector) => {
    const { text } = paletteFiles.find(({ path }) => path.endsWith(`${sep}${file}`))!;
    const rule = stripComments(text).match(/([^{}]+)\{/);
    expect(rule![1].trim().split(/\s*,\s*/)).toEqual(selector.split(/\s*,\s*/));
  });
});

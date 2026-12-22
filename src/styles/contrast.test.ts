/// <reference types="node" />
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { contrastRatio, type Rgb } from "@burrow/ui";
import { paletteColors } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const SCHEMES = ["light", "dark"] as const;

const sheets = Object.fromEntries(
  SCHEMES.map((scheme) => [scheme, readFileSync(join(resolve(process.cwd(), "src"), "styles", "palettes", `${scheme}.css`), "utf8")]),
);

// "system" is left out: its colors come from the CSS `AccentColor` keyword, which only the browser resolves.
const ACCENTS = ["orange", "gold", "red", "magenta", "purple", "indigo", "blue", "teal", "graphite"] as const;

/** Contrast of `fg` on `bg`, both over the panel when translucent. */
function panelContrast(css: string, overrides: Record<string, string> = {}) {
  const colors = paletteColors(css, overrides);
  const panel: Rgb = colors.color("--panel-bg", [1, 1, 1]);
  return (fg: string, bg: string) => {
    const background = colors.color(bg, panel);
    return contrastRatio(colors.color(fg, background), background);
  };
}

describe("oklch(from var(--x) L calc(c * p) h)", () => {
  const tinted = (value: string) => panelContrast("", { "--hue": "#ac8e68", "--panel-bg": "#ffffff", "--t": value, "--on-t": "#000000" })("--on-t", "--t");

  it("is white against black when L is 1 and black on black when L is 0, with p 0", () => {
    expect(tinted("oklch(from var(--hue) 1 calc(c * 0) h)")).toBeCloseTo(21, 1);
    expect(tinted("oklch(from var(--hue) 0 calc(c * 0) h)")).toBeCloseTo(1, 1);
  });

  it("is the gray of lightness L when p is 0 (luminance L cubed)", () => {
    expect(tinted("oklch(from var(--hue) 0.9467 calc(c * 0)  h)")).toBeCloseTo(17.97, 1);
  });

  it("keeps the lightness L when the hue's chroma is added", () => {
    const gray = tinted("oklch(from var(--hue) 0.9 calc(c * 0) h)");
    expect(tinted("oklch(from var(--hue) 0.9 calc(c * 0.5) h)")).toBeCloseTo(gray, 0);
  });
});

describe.each(SCHEMES)("%s palette contrast", (scheme) => {
  const ratio = panelContrast(sheets[scheme]);

  it.each(ACCENTS)("the %s accent's text shade reads at 4.5:1 on the panel", (accent) => {
    expect(ratio(`--accent-hue-${accent}-text`, "--panel-bg")).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["--text", "--text-secondary", "--text-tertiary", "--text-muted"])("%s reads at 4.5:1 on the panel", (fg) => {
    expect(ratio(fg, "--panel-bg")).toBeGreaterThanOrEqual(4.5);
  });

  describe.each(["--sidebar-bg", "--settings-nav-bg"])("on %s", (bg) => {
    it.each(["--text", "--text-secondary"])("%s reads at 4.5:1", (fg) => {
      expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
    });
  });

  it.each(["--text-muted", "--text-tertiary"])("%s meta text reads at 3:1 on the sidebar", (fg) => {
    expect(ratio(fg, "--sidebar-bg")).toBeGreaterThanOrEqual(3);
  });

  it.each(["anv", "teal", "green", "blue", "red", "violet"])("the %s pill reads at 4.5:1", (name) => {
    expect(ratio(`--pill-${name}-text`, `--pill-${name}-bg`)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["sub", "doc", "miss"])("the %s chip reads at 4.5:1", (name) => {
    expect(ratio(`--chip-${name}-text`, `--chip-${name}-bg`)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["info", "error"])("the %s banner reads at 4.5:1", (name) => {
    expect(ratio(`--banner-${name}-text`, `--banner-${name}-bg`)).toBeGreaterThanOrEqual(4.5);
  });
});

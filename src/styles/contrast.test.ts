/// <reference types="node" />
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { contrastRatio, hexToRgb, over, type Rgb } from "@burrow/ui";

const SCHEMES = ["light", "dark"] as const;

const sheets = Object.fromEntries(
  SCHEMES.map((scheme) => [scheme, readFileSync(join(resolve(process.cwd(), "src"), "styles", "palettes", `${scheme}.css`), "utf8")]),
);

// "system" is left out: its colors come from the CSS `AccentColor` keyword, which only the browser resolves.
const ACCENTS = ["orange", "gold", "red", "magenta", "purple", "indigo", "blue", "teal", "graphite"] as const;

/** Splits `a, b(c, d), e` at the commas outside parentheses. */
function splitArgs(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "(") depth++;
    else if (text[i] === ")") depth--;
    else if (text[i] === "," && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((p) => p.trim());
}

const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const fromLinear = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
const clamp01 = (c: number) => Math.min(1, Math.max(0, c));

/** sRGB (0..1) to OKLCH `[L, C, hue in degrees]`. */
function toOklch([r, g, b]: Rgb): [number, number, number] {
  const [lr, lg, lb] = [toLinear(r), toLinear(g), toLinear(b)];
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [L, Math.hypot(a, bb), ((Math.atan2(bb, a) * 180) / Math.PI + 360) % 360];
}

/** OKLCH back to sRGB (0..1), clamped to the gamut. */
function fromOklch([L, C, h]: [number, number, number]): Rgb {
  const a = C * Math.cos((h * Math.PI) / 180);
  const b = C * Math.sin((h * Math.PI) / 180);
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const [r, g, bl] = [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map((c) => clamp01(fromLinear(clamp01(c))));
  return [r, g, bl];
}

/** Mixes in OKLCH with the shorter hue arc; `shareB` is B's portion (0..1). A hue is missing where the chroma is ~0. */
function mixOklch(a: Rgb, b: Rgb, shareB: number): Rgb {
  const [la, ca, ha] = toOklch(a);
  const [lb, cb, hb] = toOklch(b);
  const EPS = 1e-4;
  let hue: number;
  if (ca < EPS && cb < EPS) hue = 0;
  else if (ca < EPS) hue = hb;
  else if (cb < EPS) hue = ha;
  else {
    let delta = hb - ha;
    if (delta > 180) delta -= 360;
    else if (delta < -180) delta += 360;
    hue = (ha + delta * shareB + 360) % 360;
  }
  return fromOklch([la + (lb - la) * shareB, ca + (cb - ca) * shareB, hue]);
}

/** Resolves a palette token (hex, rgba(), var(--x), color-mix(in oklch, A, B P%)) to a color; a translucent color lands on `bg`. */
function paletteColors(css: string) {
  function token(name: string): string {
    const m = css.match(new RegExp(`^\\s*${name}:\\s*([^;]+);`, "m"));
    if (!m) throw new Error(`missing token ${name}`);
    return m[1].trim();
  }

  function resolveValue(value: string, bg: Rgb): Rgb {
    if (value.startsWith("#")) return hexToRgb(value);
    const variable = value.match(/^var\((--[\w-]+)\)$/);
    if (variable) return resolveValue(token(variable[1]), bg);
    const rgba = value.match(/^rgba\(\s*(\d+),\s*(\d+),\s*(\d+),\s*([\d.]+)\)$/);
    if (rgba) return over([+rgba[1] / 255, +rgba[2] / 255, +rgba[3] / 255], +rgba[4], bg);
    const mix = value.match(/^color-mix\(in oklch,(.*)\)$/);
    if (mix) {
      const [first, second] = splitArgs(mix[1]);
      const parse = (arg: string) => {
        const m = arg.match(/^(.+?)(?:\s+([\d.]+)%)?$/)!;
        return { color: resolveValue(m[1], bg), share: m[2] === undefined ? undefined : +m[2] / 100 };
      };
      const a = parse(first);
      const b = parse(second);
      return mixOklch(a.color, b.color, b.share ?? (a.share === undefined ? 0.5 : 1 - a.share));
    }
    throw new Error(`cannot resolve ${value}`);
  }

  const panel = resolveValue(token("--panel-bg"), [1, 1, 1]);

  /** Contrast of `fg` on `bg`, both over the panel when translucent. */
  return (fg: string, bg: string) => {
    const background = resolveValue(token(bg), panel);
    return contrastRatio(resolveValue(token(fg), background), background);
  };
}

describe("color-mix in oklch", () => {
  const mixed = (value: string) => {
    const css = [":root {", "--a: #000000;", "--b: #ffffff;", "--panel-bg: #ffffff;", `--m: ${value};`, "--on-b: #000000;", "}"].join("\n");
    return paletteColors(css)("--on-b", "--m");
  };

  it("is the black on white contrast when B takes 100%", () => {
    expect(mixed("color-mix(in oklch, var(--a), var(--b) 100%)")).toBeCloseTo(21, 1);
  });

  it("is 1 when A keeps 100%", () => {
    expect(mixed("color-mix(in oklch, var(--a), var(--b) 0%)")).toBeCloseTo(1, 1);
  });

  it("mixes black and white to the perceptual mid gray, lighter than the srgb mix", () => {
    expect(mixed("color-mix(in oklch, var(--a), var(--b))")).toBeGreaterThan(3.2);
  });

  it("takes B's share from the remainder when only A has a percentage", () => {
    expect(mixed("color-mix(in oklch, var(--a) 30%, var(--b))")).toBeCloseTo(mixed("color-mix(in oklch, var(--a), var(--b) 70%)"), 5);
  });
});

describe.each(SCHEMES)("%s palette contrast", (scheme) => {
  const ratio = paletteColors(sheets[scheme]);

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

// The colors of `theme.css`, checked: what people read keeps the contrast of WCAG 2.1 AA
// in both themes, the two copies of the dark theme are the same, and components keep to the
// names of the theme.

/// <reference types="vite/client" />
import { expect, test } from "vitest";
import controls from "./controls.css?raw";
import { ICONS } from "./icons/icons";
import written from "./theme.css?raw";

/** Every component of the apps, by its path, with its text. */
const COMPONENTS: Record<string, string> = import.meta.glob("../../{ui,write,stage,talk,library}/src/**/*.svelte", {
  query: "?raw",
  import: "default",
  eager: true,
});

const theme = written.replace(/\/\*[\s\S]*?\*\//g, "");

type Tokens = Record<string, string>;

/** The names defined in the block that starts at a selector, from a place of the file on. */
function block(selector: string, from = 0): Tokens {
  const start = theme.indexOf(`${selector} {`, from);
  const body = theme.slice(theme.indexOf("{", start) + 1, theme.indexOf("}", start));
  return Object.fromEntries([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((found) => [found[1], found[2]]));
}

const light = block(":root");
const dark = block(":root", theme.indexOf("@media (prefers-color-scheme: dark)"));
const always = block(".always-dark");

type Color = [red: number, green: number, blue: number, alpha: number];

/** Reads `#rrggbb` or `rgba(…)`. */
function color(text: string): Color {
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(text);
  if (hex) return [parseInt(hex[1]!, 16), parseInt(hex[2]!, 16), parseInt(hex[3]!, 16), 1];
  const parts = /^rgba\(([^)]+)\)$/.exec(text)?.[1]?.split(",").map(Number);
  if (parts?.length !== 4) throw new Error(`not a color this test reads: ${text}`);
  return parts as unknown as Color;
}

/** A color laid over an opaque one. */
function over(top: Color, under: Color): Color {
  const mixed = [0, 1, 2].map((at) => top[at]! * top[3] + under[at]! * (1 - top[3]));
  return [mixed[0]!, mixed[1]!, mixed[2]!, 1];
}

/** The luminance of an opaque color, as WCAG defines it. */
function luminance(of: Color): number {
  const [red, green, blue] = of.slice(0, 3).map((part) => {
    const share = part / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red! + 0.7152 * green! + 0.0722 * blue!;
}

/** The contrast of two opaque colors, from 1 to 21. */
function contrast(one: Color, other: Color): number {
  const [low, high] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (high! + 0.05) / (low! + 0.05);
}

const SURFACES = ["--desk", "--panel", "--surface", "--field", "--button"];
const SOFT = ["--accent-soft", "--error-soft", "--warning-soft"];

/** Text, the backgrounds it is read on, and the contrast it needs. */
const PAIRS: { ink: string; on: string[]; least: number }[] = [
  { ink: "--ink", on: [...SURFACES, ...SOFT], least: 4.5 },
  { ink: "--ink-soft", on: [...SURFACES, "--accent-soft", "--warning-soft"], least: 4.5 },
  { ink: "--accent", on: ["--panel", "--surface", "--field", "--button", "--accent-soft"], least: 4.5 },
  { ink: "--error", on: ["--panel", "--surface", "--field", "--error-soft"], least: 4.5 },
  { ink: "--warning", on: ["--panel", "--surface", "--warning-soft"], least: 4.5 },
  { ink: "--success", on: ["--panel", "--surface", "--field"], least: 4.5 },
  { ink: "--accent-ink", on: ["--accent-fill", "--accent-fill-hover"], least: 4.5 },
  { ink: "--paper-ink", on: ["--paper"], least: 4.5 },
  { ink: "--paper-ink-soft", on: ["--paper"], least: 4.5 },
  { ink: "--paper-accent", on: ["--paper"], least: 4.5 },
  { ink: "--screen-ink", on: ["--screen"], least: 4.5 },
  // What is not text but must be seen: the edge of a field, the ring of the keyboard.
  { ink: "--line-strong", on: ["--desk", "--panel", "--surface", "--field", ...SOFT], least: 3 },
];

for (const [name, tokens] of [["light", light], ["dark", { ...light, ...dark }]] as const) {
  test(`text keeps enough contrast in the ${name} theme`, () => {
    const weak: string[] = [];
    for (const { ink, on, least } of PAIRS) {
      for (const under of on) {
        const found = contrast(color(tokens[ink]!), color(tokens[under]!));
        if (found < least) weak.push(`${ink} on ${under}: ${found.toFixed(2)}, needs ${least}`);
      }
    }
    expect(weak).toEqual([]);
  });

  test(`text under the pointer stays readable in the ${name} theme`, () => {
    for (const under of ["--panel", "--surface", "--button", "--accent-soft"]) {
      for (const veil of ["--hover", "--pressed"]) {
        const ground = over(color(tokens[veil]!), color(tokens[under]!));
        expect(contrast(color(tokens["--ink"]!), ground), `${veil} over ${under}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
}

test("the two copies of the dark theme are the same", () => {
  expect(always).toEqual(dark);
});

test("the dark theme only changes names the light one has", () => {
  expect(Object.keys(dark).filter((name) => !(name in light))).toEqual([]);
});

test("components only use names the theme has", () => {
  const unknown = Object.entries({ ...COMPONENTS, "controls.css": controls }).flatMap(([path, text]) =>
    [...text.matchAll(/var\((--[\w-]+)/g)].filter((found) => !(found[1]! in light)).map((found) => `${path}: ${found[1]}`),
  );
  expect(unknown).toEqual([]);
});

test("components have no color of their own", () => {
  // The panel of the debug mode is a black glass over anything, by design.
  const own = Object.entries(COMPONENTS)
    .filter(([path]) => !path.endsWith("DebugPanel.svelte"))
    .flatMap(([path, text]) => {
      const style = text.slice(text.lastIndexOf("<style>")).replace(/url\([^)]*\)/g, "");
      return [...style.matchAll(/#[0-9a-f]{3,8}\b/gi)].map((found) => `${path}: ${found[0]}`);
    });
  expect(own).toEqual([]);
  expect(Object.keys(COMPONENTS).length).toBeGreaterThan(80);
});

test("every icon is drawn inside its square", () => {
  for (const [name, drawing] of Object.entries(ICONS)) {
    expect(drawing.lines ?? drawing.filled, name).toMatch(/^M/);
    // Only the numbers of absolute moves are places; they are enough to catch a slip.
    for (const found of `${drawing.lines ?? ""}${drawing.filled ?? ""}`.matchAll(/M\s*(-?[\d.]+)[ ,]?(-?[\d.]+)/g)) {
      expect(Number(found[1]), name).toBeGreaterThanOrEqual(1);
      expect(Number(found[1]), name).toBeLessThanOrEqual(15);
      expect(Number(found[2]), name).toBeGreaterThanOrEqual(1);
      expect(Number(found[2]), name).toBeLessThanOrEqual(15);
    }
  }
});

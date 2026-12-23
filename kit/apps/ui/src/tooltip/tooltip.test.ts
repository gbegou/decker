import { expect, test } from "vitest";
import { besideControl } from "./place";

const window = { width: 1000, height: 600 };
const tip = { width: 120, height: 24 };

test("a tooltip is centred under its control, over it at the bottom, and never out of the window", () => {
  expect(besideControl({ left: 500, top: 10, right: 528, bottom: 38 }, tip, window)).toEqual({ left: 454, top: 44 });
  expect(besideControl({ left: 500, top: 570, right: 528, bottom: 596 }, tip, window)).toEqual({ left: 454, top: 540 });
  expect(besideControl({ left: 0, top: 10, right: 28, bottom: 38 }, tip, window).left).toBe(6);
  expect(besideControl({ left: 970, top: 10, right: 998, bottom: 38 }, tip, window).left).toBe(874);
});

test("the tooltip of an entry of a menu goes to its side, so that the next entry stays in sight", () => {
  expect(besideControl({ left: 10, top: 100, right: 270, bottom: 126 }, tip, window, true)).toEqual({ left: 276, top: 100 });
  expect(besideControl({ left: 730, top: 100, right: 990, bottom: 126 }, tip, window, true)).toEqual({ left: 604, top: 100 });
});

test("no element asks the browser for its own tooltip", () => {
  // A choice of a list is drawn by the system: only the browser's tooltip can show there.
  const sources = import.meta.glob("../../../*/src/**/*.svelte", { query: "?raw", import: "default", eager: true });
  const found: string[] = [];
  for (const [file, source] of Object.entries(sources as Record<string, string>)) {
    const markup = source.replace(/<script[^]*?<\/script>/g, "").replace(/<!--[^]*?-->/g, "");
    for (const { index } of markup.matchAll(/\s(title=|\{title\})/g)) {
      const tag = [...markup.slice(0, index).matchAll(/<([A-Za-z][\w.]*)/g)].at(-1)?.[1] ?? "";
      if (/^[a-z]/.test(tag) && tag !== "option") found.push(`${file}: <${tag}>`);
    }
  }
  expect(Object.keys(sources).length).toBeGreaterThan(50);
  expect(found, "write `data-tip` in place of `title`").toEqual([]);
});

import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Style } from "../wire/Style";
import type { Theme } from "../wire/Theme";
import { blendOf, clearnessOf, colorsOf, colorsUnder, isBlend, partsOfBlend, rolesOffered, seenAt, shownColor, toned, withStop } from "./colors";

const NONE: Style = { font: null, size: null, color: null, accent: null, quiet: null, palette: [] };
const RED = { red: 200, green: 0, blue: 0 };
const GOLD = { red: 220, green: 160, blue: 40 };
const NAVY = { red: 17, green: 28, blue: 46 };

const theme: Theme = { name: "Night", style: { ...NONE, accent: RED, palette: [GOLD, NAVY] }, background: NAVY, elements: [], placeholders: [] };
const layout: SlideLayout = {
  name: "Section",
  theme: "Night",
  style: { ...NONE, accent: GOLD },
  background: null,
  elements: [],
  placeholders: [],
  hide_theme_elements: false,
};
const model = { themes: [theme], layouts: [layout] } as unknown as Presentation;

test("a layout changes the colors it says, and takes the others from its theme", () => {
  expect(colorsUnder(model, "Section")).toMatchObject({ accent: GOLD, color2: NAVY, color3: GOLD, background: NAVY, palette: 2 });
  expect(colorsUnder(model, "Night").accent).toEqual(RED);
  expect(colorsUnder(model, null).background).toEqual({ red: 255, green: 255, blue: 255 });
});

test("only the colors a theme has are offered, and the one in use", () => {
  const colors = colorsUnder(model, "Night");
  expect(rolesOffered(colors, null)).toEqual(["text", "background", "accent", "quiet", "color1", "color2"]);
  expect(rolesOffered(colors, "color5")).toContain("color5");
  expect(rolesOffered(colors, RED)).not.toContain("color5");
});

test("a color of the theme is shown as it is there, and one of its own as itself", () => {
  const colors = colorsUnder(model, "Night");
  expect(shownColor("accent", colors)).toEqual(RED);
  expect(shownColor(GOLD, colors)).toEqual(GOLD);
  expect(shownColor("accent", null)).toEqual({ red: 0, green: 0, blue: 0 });
});

test("a lighter or darker color is the one the page has, and is offered while in use", () => {
  const blue = { red: 0x44, green: 0x72, blue: 0xc4 };
  expect(toned(blue, 40)).toEqual({ red: 0x8f, green: 0xaa, blue: 0xdc });
  expect(toned(blue, -25)).toEqual({ red: 0x2f, green: 0x55, blue: 0x97 });
  expect(toned({ red: 0, green: 0, blue: 0 }, 50)).toEqual({ red: 128, green: 128, blue: 128 });
  const colors = colorsUnder(model, "Night");
  expect(shownColor("accent+40", colors)).toEqual(toned(RED, 40));
  expect(rolesOffered(colors, "accent+40").at(-1)).toBe("accent+40");
});

const PAPER = { red: 255, green: 255, blue: 255 };

test("a gradient is read and written as the file has it, and counts as the color in its middle", () => {
  const ends = [
    { color: "accent-20" as const, at: 0 },
    { color: PAPER, at: 100 },
  ];
  const blend = blendOf(ends, { angle: 450 });
  expect(blend).toBe("accent-20 to #ffffff at 90");
  expect(partsOfBlend(blend)).toEqual({ stops: ends, way: { angle: 90 } });
  expect([isBlend(blend), isBlend("accent-20"), isBlend(RED), isBlend("accent/40")]).toEqual([true, false, false, false]);
  const behind = "#c80000 to #111c2e at 0";
  expect(shownColor(behind, null)).toEqual({ red: 108, green: 14, blue: 23 });
  expect(colorsOf({ ...theme, background: behind }).dark).toBe(true);
  expect(rolesOffered(colorsUnder(model, "Night"), blend)).not.toContain(blend);
});

test("a gradient has colors in between, with their places, along a line or around a point", () => {
  const text = "accent to #ffffff/50 30% to text/0 around 50 -80";
  const { stops, way } = partsOfBlend(text);
  expect(stops).toEqual([
    { color: "accent", at: 0 },
    { color: "#ffffff/50", at: 30 },
    { color: "text/0", at: 100 },
  ]);
  expect(way).toEqual({ x: 50, y: -80 });
  expect(blendOf(stops, way)).toBe(text);
  // One more is put in the widest gap, and one that is moved takes its place among the others.
  const more = withStop(stops, null);
  expect(more.map((stop) => stop.at)).toEqual([0, 30, 65, 100]);
  expect(more[2]!.color).toEqual({ red: 127, green: 127, blue: 127 });
  expect(blendOf(stops.with(0, { color: "accent", at: 60 }), { angle: 0 })).toBe("#ffffff/50 30% to accent 60% to text/0 at 0");
  expect(shownColor("#000000 to #ffffff 40% to #000000 at 0", null)).toEqual({ red: 212, green: 212, blue: 212 });
});

test("a color that is seen through is offered and shown as its full color", () => {
  const colors = colorsUnder(model, "Night");
  expect(clearnessOf("#c80000/40")).toEqual({ color: RED, seen: 40 });
  expect(clearnessOf("accent+40")).toEqual({ color: "accent+40", seen: 100 });
  expect([seenAt(RED, 40), seenAt("accent", 100), seenAt("accent", -3)]).toEqual(["#c80000/40", "accent", "accent/0"]);
  expect(shownColor("accent-20/40", colors)).toEqual(toned(RED, -20));
});

test("the text is one that is read on the slide, which is dark or not", () => {
  const sea: Theme = { ...theme, background: null, style: { ...NONE, color: NAVY } };
  expect(colorsOf(sea)).toMatchObject({ text: NAVY, dark: false });
  expect(colorsOf(sea, null, "text")).toMatchObject({ text: { red: 255, green: 255, blue: 255 }, dark: true });
});

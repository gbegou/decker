import { expect, test } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Style } from "../wire/Style";
import type { Theme } from "../wire/Theme";
import { colorsUnder, rolesOffered, shownColor } from "./colors";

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

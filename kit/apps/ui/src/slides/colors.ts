// The colors of a theme, by what they are for. What is painted with one of them
// (`"accent"`) follows the theme; what has a color of its own (`Color`) keeps it.
// `colorsOf` works them out as the session does (`decker-slides/src/colors.rs`).

import { getContext, setContext } from "svelte";
import type { Rgb } from "../document/fields";
import type { Paint } from "../wire/Paint";
import type { Presentation } from "../wire/Presentation";
import type { Role } from "../wire/Role";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Theme } from "../wire/Theme";

/** The roles, in the order they are offered; the last five are those of the palette. */
const ROLES: Role[] = ["text", "background", "accent", "quiet", "color1", "color2", "color3", "color4", "color5"];

/** The first role of the palette, in `ROLES`. */
const PALETTE = 4;

/** How many colors the palette of a theme has at most: as many as there are roles for. */
export const PALETTE_SIZE = ROLES.length - PALETTE;

/** The color of each role where something is painted. */
export type ThemeColors = Record<Role, Rgb> & {
  /** How many colors the palette has: the roles after them are the accent, and are not offered. */
  palette: number;
};

/** A color from its three parts. */
const rgb = (red: number, green: number, blue: number): Rgb => ({ red, green, blue });

/** The colors of the slides of a layout (or of a theme used as one). */
export function colorsOf(theme: Theme | null, layout: SlideLayout | null = null): ThemeColors {
  const own = layout?.style;
  const base = theme?.style;
  const accent = own?.accent ?? base?.accent ?? rgb(0x1f, 0x4e, 0x8c);
  const palette = own?.palette.length ? own.palette : (base?.palette ?? []);
  const of = (rank: number) => palette[rank] ?? accent;
  return {
    text: own?.color ?? base?.color ?? rgb(0, 0, 0),
    background: theme?.background ?? rgb(255, 255, 255),
    accent,
    quiet: own?.quiet ?? base?.quiet ?? rgb(0x76, 0x76, 0x76),
    color1: of(0),
    color2: of(1),
    color3: of(2),
    color4: of(3),
    color5: of(4),
    palette: Math.min(palette.length, PALETTE_SIZE),
  };
}

/** The colors where a layout or a theme of a name is used; those of no theme when there is none. */
export function colorsUnder(model: Presentation | null, name: string | null): ThemeColors {
  const layout = model?.layouts.find((one) => one.name === name) ?? null;
  const theme = model?.themes.find((one) => one.name === (layout ? layout.theme : name)) ?? null;
  return colorsOf(theme, layout);
}

/** The color a paint is; one of a theme is black where no theme is known. */
export function shownColor(paint: Paint, colors: ThemeColors | null): Rgb {
  if (typeof paint !== "string") return paint;
  return colors?.[paint] ?? rgb(0, 0, 0);
}

/** The roles offered where a color is chosen: those the theme has a color for, and the one in use. */
export function rolesOffered(colors: ThemeColors, used: Paint | null): Role[] {
  return ROLES.filter((role, rank) => rank < PALETTE + colors.palette || role === used);
}

/** What the window keeps the colors under, for the color fields inside it. */
const KEY = Symbol("theme colors");

/** Gives the color fields inside the component the colors of the theme, read again at each change. */
export function provideColors(colors: () => ThemeColors | null): void {
  setContext(KEY, colors);
}

/** The colors of the theme for a color field; `null` where there is no theme, as in decker Write. */
export function providedColors(): () => ThemeColors | null {
  return getContext<(() => ThemeColors | null) | undefined>(KEY) ?? (() => null);
}

// The colors of a theme, by what they are for. What is painted with one of them
// (`"accent"`) follows the theme; what has a color of its own (`Color`) keeps it.
// `colorsOf` works them out as the session does (`decker-slides/src/colors.rs`).

import { getContext, setContext } from "svelte";
import { colorOf, hexOf, type Rgb } from "../document/fields";
import type { Paint } from "../wire/Paint";
import type { Presentation } from "../wire/Presentation";
import type { Role } from "../wire/Role";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Theme } from "../wire/Theme";

/** The roles, in the order they are offered; the last five are those of the palette. */
export const ROLES: Role[] = ["text", "background", "accent", "quiet", "color1", "color2", "color3", "color4", "color5"];

/** The first role of the palette, in `ROLES`. */
const PALETTE = 4;

/** How many colors the palette of a theme has at most: as many as there are roles for. */
export const PALETTE_SIZE = ROLES.length - PALETTE;

/** The color of each role where something is painted. */
export type ThemeColors = Record<Role, Rgb> & {
  /** How many colors the palette has: the roles after them are the accent, and are not offered. */
  palette: number;
  /** Whether the slide is dark: its figures stand on a white plate. */
  dark: boolean;
};

/** A color of the theme made lighter or darker: `accent+40`. */
export type Tone = `${Role}${"+" | "-"}${number}`;

/** A gradient, as it is written: `accent to #ffffff at 90`. */
export type Blend = Exclude<Paint, Rgb | Role | Tone>;

/** One color: a paint that is no gradient. */
export type OneColor = Exclude<Paint, Blend>;

/** A color from its three parts. */
const rgb = (red: number, green: number, blue: number): Rgb => ({ red, green, blue });

/** White and black, the background and the text where nobody chose them. */
export const WHITE = rgb(255, 255, 255);
const BLACK = rgb(0, 0, 0);

/** The luminance of a color, from 0 to 1 (as `luminance` of the session). */
function luminance(color: Rgb): number {
  const light = (channel: number) => (channel / 255) ** 2.2;
  return 0.2126 * light(color.red) + 0.7152 * light(color.green) + 0.0722 * light(color.blue);
}

/** How well a color is told from another, from 1 to 21. */
function contrast(one: Rgb, other: Rgb): number {
  const [low, high] = [luminance(one) + 0.05, luminance(other) + 0.05].sort((a, b) => a - b) as [number, number];
  return high / low;
}

/** A color made lighter by a percentage, or darker when it is negative (as `toned` of the session). */
export function toned(color: Rgb, light: number): Rgb {
  const parts = [color.red, color.green, color.blue].map((part) => part / 255) as [number, number, number];
  const [high, low] = [Math.max(...parts), Math.min(...parts)];
  const lightness = (high + low) / 2;
  const share = light / 100;
  const next = lightness * (1 - Math.abs(share)) + Math.max(share, 0);
  // The hue and the saturation stay: each part keeps its place between the lowest and the highest.
  const room = 1 - Math.abs(2 * lightness - 1);
  const chroma = room > 0 ? ((high - low) / room) * (1 - Math.abs(2 * next - 1)) : 0;
  const place = (part: number) => (high > low ? (part - low) / (high - low) : 0);
  const [red, green, blue] = parts.map((part) => Math.round((next - chroma / 2 + place(part) * chroma) * 255));
  return rgb(red!, green!, blue!);
}

/**
 * The colors of the slides of a layout (or of a theme used as one), on a background of their own or on
 * the layout's. A text that would not be read there is white or black, as on the page.
 */
export function colorsOf(theme: Theme | null, layout: SlideLayout | null = null, background: Paint | null = null): ThemeColors {
  const plain = chosenColors(theme, layout);
  const behind = shownColor(background ?? layout?.background ?? theme?.background ?? WHITE, plain);
  const dark = contrast(WHITE, behind) > contrast(BLACK, behind);
  const text = contrast(plain.text, behind) >= 2 ? plain.text : dark ? WHITE : BLACK;
  return { ...plain, text, dark };
}

/** The colors as the theme and the layout say them. */
function chosenColors(theme: Theme | null, layout: SlideLayout | null): ThemeColors {
  const own = layout?.style;
  const base = theme?.style;
  const accent = own?.accent ?? base?.accent ?? rgb(0x1f, 0x4e, 0x8c);
  const palette = own?.palette.length ? own.palette : (base?.palette ?? []);
  const of = (rank: number) => palette[rank] ?? accent;
  return {
    text: own?.color ?? base?.color ?? BLACK,
    background: shownColor(theme?.background ?? WHITE, null),
    accent,
    quiet: own?.quiet ?? base?.quiet ?? rgb(0x76, 0x76, 0x76),
    color1: of(0),
    color2: of(1),
    color3: of(2),
    color4: of(3),
    color5: of(4),
    palette: Math.min(palette.length, PALETTE_SIZE),
    dark: false,
  };
}

/**
 * The colors where a layout or a theme of a name is used, on a slide with this background if it has one
 * of its own; those of no theme when there is none.
 */
export function colorsUnder(model: Presentation | null, name: string | null, background: Paint | null = null): ThemeColors {
  const layout = model?.layouts.find((one) => one.name === name) ?? null;
  const theme = model?.themes.find((one) => one.name === (layout ? layout.theme : name)) ?? null;
  return colorsOf(theme, layout, background);
}

/** Whether a color of the theme is made lighter or darker. */
export const isTone = (paint: Role | Tone): paint is Tone => /[+-]/.test(paint);

/** The color a tone is made from, and by how many percent it is lighter; below 0, darker. */
export function partsOf(tone: Tone): { role: Role; light: number } {
  const at = tone.search(/[+-]/);
  return { role: tone.slice(0, at) as Role, light: Number(tone.slice(at)) };
}

/** Whether a paint is a gradient. */
export const isBlend = (paint: Paint): paint is Blend => typeof paint === "string" && paint.includes(" to ");

/** The two colors of a gradient, and where it goes in degrees: 0 to the right, 90 down. */
export function endsOf(blend: Blend): { from: OneColor; to: OneColor; angle: number } {
  const [from, rest] = blend.split(" to ") as [string, string];
  const [to, angle] = rest.split(" at ") as [string, string];
  const end = (text: string) => colorOf(text) ?? (text as Role | Tone);
  return { from: end(from), to: end(to), angle: Number(angle) };
}

/** A gradient from its two colors, going at an angle in whole degrees. */
export function blendOf(from: OneColor, to: OneColor, angle: number): Blend {
  const end = (color: OneColor) => (typeof color === "string" ? color : hexOf(color));
  return `${end(from)} to ${end(to)} at ${((Math.round(angle) % 360) + 360) % 360}`;
}

/**
 * The color a paint is, the one in the middle of a gradient (as the session has it); one of a theme is black where no
 * theme is known.
 */
export function shownColor(paint: Paint, colors: ThemeColors | null): Rgb {
  if (typeof paint !== "string") return paint;
  if (isBlend(paint)) {
    const { from, to } = endsOf(paint);
    const [one, other] = [shownColor(from, colors), shownColor(to, colors)];
    const half = (a: number, b: number) => Math.floor((a + b) / 2);
    return rgb(half(one.red, other.red), half(one.green, other.green), half(one.blue, other.blue));
  }
  if (!isTone(paint)) return colors?.[paint] ?? BLACK;
  const { role, light } = partsOf(paint);
  return toned(colors?.[role] ?? BLACK, light);
}

/** The roles offered where a color is chosen: those the theme has a color for, and the one in use. */
export function rolesOffered(colors: ThemeColors, used: Paint | null): (Role | Tone)[] {
  const roles = ROLES.filter((role, rank) => rank < PALETTE + colors.palette || role === used);
  // decker offers no tones, but keeps those a PowerPoint file brings.
  return typeof used === "string" && !isBlend(used) && isTone(used) ? [...roles, used] : roles;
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

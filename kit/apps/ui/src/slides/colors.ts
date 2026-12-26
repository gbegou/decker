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

/** A color that is seen through, as it is written: `accent/40`, of which 40 % is seen. */
export type Clear = `${string}/${number}`;

/** A gradient, as it is written: `accent to #ffffff at 90`, `accent to text/50 30% to #ffffff around 50 50`. */
export type Blend = Exclude<Paint, Rgb | Role | Tone | Clear>;

/** One color: a paint that is no gradient. */
export type OneColor = Exclude<Paint, Blend>;

/** One color of which all is seen. */
export type FullColor = Exclude<OneColor, Clear>;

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

/** Whether a paint is one color that is seen through. */
export const isClear = (paint: Paint): paint is Clear => typeof paint === "string" && !isBlend(paint) && paint.includes("/");

/** The full color of a paint that is no gradient, and how much of it is seen, in percent. */
export function clearnessOf(paint: OneColor): { color: FullColor; seen: number } {
  if (typeof paint !== "string") return { color: paint, seen: 100 };
  const [text, seen] = paint.split("/") as [string, string | undefined];
  return { color: colorOf(text) ?? (text as Role | Tone), seen: seen === undefined ? 100 : Number(seen) };
}

/** A color of which only a part is seen, in percent; all of it from 100 on. */
export function seenAt(color: FullColor, seen: number): OneColor {
  const share = Math.max(Math.round(seen), 0);
  return share >= 100 ? color : `${typeof color === "string" ? color : hexOf(color)}/${share}`;
}

/** A color of a gradient, and where it is on the way, in percent. */
export type Stop = { color: OneColor; at: number };

/** How a gradient goes: along a line at an angle in degrees, 0 to the right, 90 down; or around a point, in percent. */
export type Way = { angle: number } | { x: number; y: number };

/** How many colors a gradient has at most (`Blend::MOST` of the session). */
export const MOST_STOPS = 6;

/** Where a color of a gradient is when the text does not say it: at the same distance from its neighbors. */
const usualPlace = (rank: number, count: number): number => Math.floor((rank * 100) / Math.max(count - 1, 1));

/** The colors of a gradient, and how it goes. */
export function partsOfBlend(blend: Blend): { stops: Stop[]; way: Way } {
  const [colors, point] = blend.split(" around ") as [string, string | undefined];
  const [list, angle] = colors.split(" at ") as [string, string | undefined];
  const words = list.split(" to ");
  const stops = words.map((word, rank) => {
    const [text, place] = word.split(" ") as [string, string | undefined];
    const at = place === undefined ? usualPlace(rank, words.length) : Number.parseInt(place, 10);
    return { color: colorOf(text) ?? (text as Role | Tone | Clear), at };
  });
  if (point === undefined) return { stops, way: { angle: Number(angle) } };
  const [x, y] = point.split(" ").map(Number) as [number, number];
  return { stops, way: { x, y } };
}

/** A gradient from its colors, in the order of their places, going at an angle in whole degrees or around a point. */
export function blendOf(stops: Stop[], way: Way): Blend {
  const sorted = [...stops].sort((one, other) => one.at - other.at);
  const words = sorted.map(({ color, at }, rank) => {
    const text = typeof color === "string" ? color : hexOf(color);
    return at === usualPlace(rank, sorted.length) ? text : `${text} ${at}%`;
  });
  const end = "angle" in way ? `at ${((Math.round(way.angle) % 360) + 360) % 360}` : `around ${Math.round(way.x)} ${Math.round(way.y)}`;
  return `${words.join(" to ")} ${end}` as Blend;
}

/** The colors of a gradient with one more, in the middle of its widest gap, as it is there; `colors` are those of the theme. */
export function withStop(stops: Stop[], colors: ThemeColors | null): Stop[] {
  const gap = (rank: number) => stops[rank + 1]!.at - stops[rank]!.at;
  const ranks = stops.slice(1).map((_, rank) => rank);
  const widest = ranks.reduce((best, rank) => (gap(rank) > gap(best) ? rank : best), 0);
  const [one, other] = [stops[widest]!, stops[widest + 1]!];
  const color = mixed(shownColor(one.color, colors), shownColor(other.color, colors), 0.5);
  return stops.toSpliced(widest + 1, 0, { color, at: Math.floor((one.at + other.at) / 2) });
}

/** The color between two, `share` of the way from the first to the second, from 0 to 1. */
function mixed(one: Rgb, other: Rgb, share: number): Rgb {
  const mix = (a: number, b: number) => Math.floor(a + (b - a) * share);
  return rgb(mix(one.red, other.red), mix(one.green, other.green), mix(one.blue, other.blue));
}

/** The color in the middle of a gradient (as `middle` of the session). */
function middle(stops: Stop[], colors: ThemeColors | null): Rgb {
  const found = stops.findIndex((stop) => stop.at >= 50);
  const after = found < 0 ? stops.length - 1 : found;
  const [one, other] = [stops[Math.max(after - 1, 0)]!, stops[after]!];
  const way = other.at - one.at;
  const share = way > 0 ? Math.min((50 - one.at) / way, 1) : 1;
  return mixed(shownColor(one.color, colors), shownColor(other.color, colors), share);
}

/**
 * The color a paint is when all of it is seen, the one in the middle of a gradient (as the session has it); one of a
 * theme is black where no theme is known.
 */
export function shownColor(paint: Paint, colors: ThemeColors | null): Rgb {
  if (typeof paint !== "string") return paint;
  if (isBlend(paint)) {
    return middle(partsOfBlend(paint).stops, colors);
  }
  if (isClear(paint)) return shownColor(clearnessOf(paint).color, colors);
  if (!isTone(paint)) return colors?.[paint] ?? BLACK;
  const { role, light } = partsOf(paint);
  return toned(colors?.[role] ?? BLACK, light);
}

/** The roles offered where a color is chosen: those the theme has a color for, and the one in use. */
export function rolesOffered(colors: ThemeColors, used: Paint | null): (Role | Tone)[] {
  const roles = ROLES.filter((role, rank) => rank < PALETTE + colors.palette || role === used);
  // decker offers no tones, but keeps those a PowerPoint file brings.
  return typeof used === "string" && !isBlend(used) && !isClear(used) && isTone(used) ? [...roles, used] : roles;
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

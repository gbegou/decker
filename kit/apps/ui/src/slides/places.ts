// The places of a layout: where the title and the texts of the slides that use it stand.
// They are outlined on the canvas while the layout is edited, and set in its panel
// (parts/slides/Places.svelte).

import type { Container } from "../wire/Container";
import type { Placeholder } from "../wire/Placeholder";
import type { Presentation } from "../wire/Presentation";
import type { Rect } from "../wire/Rect";
import type { Size } from "../wire/Size";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Theme } from "../wire/Theme";
import { say } from "../words/words";

/** The kinds of places a person can add. */
export const PLACE_KINDS = ["title", "subtitle", "body"] as const;
export type PlaceKind = (typeof PLACE_KINDS)[number];

/** The kind of a place: its name without the digits at its end, `body` for `body2`. */
export function kindOf(name: string): string {
  return name.replace(/\d+$/, "");
}

/** What a place is called: "Title", "Text 2". */
export function placeName(name: string): string {
  const kind = kindOf(name);
  const known = PLACE_KINDS.find((one) => one === kind);
  return known ? `${say(`place.${known}`)} ${name.slice(kind.length)}`.trim() : name;
}

/** The places the slides of a layout or a theme have, with where each stands. */
export function placesOf(model: Presentation | null, design: Container | null): { name: string; rect: Rect }[] {
  if (!model || !design) return [];
  const layout = design.type === "Layout" ? model.layouts.find((one) => one.name === design.value) : undefined;
  const themeName = design.type === "Theme" ? design.value : layout?.theme;
  const theme = model.themes.find((one) => one.name === themeName);
  const placeholders = (layout ?? theme)?.placeholders ?? [];
  // A place of a layout with no rectangle stands where its theme's of the same kind does.
  const fallback = (name: string) => theme?.placeholders.find((one) => one.name === kindOf(name))?.rect ?? null;
  return placeholders.flatMap(({ name, rect }) => {
    const where = rect ?? fallback(name);
    return where ? [{ name, rect: where }] : [];
  });
}

/** A layout or a theme with one place more, of a kind, in the middle of the slide. */
export function withPlace<T extends SlideLayout | Theme>(design: T, kind: PlaceKind, size: Size): T {
  const taken = new Set(design.placeholders.map((one) => one.name));
  let name: string = kind;
  for (let number = 2; taken.has(name); number += 1) name = `${kind}${number}`;
  const height = kind === "body" ? size.height / 2 : size.height / 6;
  const rect = { x: size.width / 10, y: (size.height - height) / 2, width: (size.width * 8) / 10, height };
  const style = { size: null, bold: null, color: null, font: null, align: null, bullets: null, vertical: null };
  const place: Placeholder = { name, rect, style, prefix: "" };
  return { ...design, placeholders: [...design.placeholders, place] };
}

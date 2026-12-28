// The placeholders of a layout: where the title and the texts of the slides that use it stand.
// They are outlined on the canvas while the layout is edited, and set in its panel
// (parts/slides/Placeholders.svelte).

import type { Container } from "../wire/Container";
import type { Placeholder } from "../wire/Placeholder";
import type { PlaceholderStyle } from "../wire/PlaceholderStyle";
import type { Presentation } from "../wire/Presentation";
import type { Rect } from "../wire/Rect";
import type { Slide } from "../wire/Slide";
import type { Size } from "../wire/Size";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Theme } from "../wire/Theme";
import { say } from "../words/words";

/** The kinds of placeholders a person can add. */
export const PLACEHOLDER_KINDS = ["title", "subtitle", "body"] as const;
export type PlaceholderKind = (typeof PLACEHOLDER_KINDS)[number];

/** The kind of a placeholder: its name without the digits at its end, `body` for `body2`. */
export function kindOf(name: string): string {
  return name.replace(/\d+$/, "");
}

/** What a placeholder is called: "Title", "Text 2". */
export function placeholderName(name: string): string {
  const kind = kindOf(name);
  const known = PLACEHOLDER_KINDS.find((one) => one === kind);
  return known ? `${say(`placeholder.${known}`)} ${name.slice(kind.length)}`.trim() : name;
}

/** The placeholder of a theme that one of its layouts takes from: of the same name, else of the same kind. */
export function baseOf(theme: Theme | null | undefined, name: string): Placeholder | null {
  const all = theme?.placeholders ?? [];
  return all.find((one) => one.name === name) ?? all.find((one) => kindOf(one.name) === kindOf(name)) ?? null;
}

/**
 * A placeholder of a layout as its fields show it: its place and its check boxes, which cannot
 * be empty, filled in from its theme's. What is a text or a number stays empty, and the field
 * says in gray what the theme gives.
 */
export function shownOver(own: Placeholder, base: Placeholder | null): Placeholder {
  const { bold, bullets } = own.style;
  const style = { ...own.style, bold: bold ?? base?.style.bold ?? null, bullets: bullets ?? base?.style.bullets ?? null };
  return { ...own, rect: own.rect ?? base?.rect ?? null, style };
}

/** A placeholder after a field of what is `shown` of it was changed: only that is made its own. */
export function changedFrom(own: Placeholder, shown: Placeholder, after: Placeholder): Placeholder {
  const same = <T,>(one: T, other: T) => JSON.stringify(one) === JSON.stringify(other);
  return {
    ...after,
    rect: same(after.rect, shown.rect) ? own.rect : after.rect,
    style: {
      ...after.style,
      bold: after.style.bold === shown.style.bold ? own.style.bold : after.style.bold,
      bullets: after.style.bullets === shown.style.bullets ? own.style.bullets : after.style.bullets,
    },
  };
}

/** A style that says nothing. */
function noStyle(): PlaceholderStyle {
  return { size: null, bold: null, color: null, font: null, align: null, bullets: null, vertical: null, space_before: null, space_after: null, line_spacing: null, mark: null, levels: [] };
}

/** A placeholder that says nothing of its own: all of it is its theme's. */
export function asTheme(own: Placeholder): Placeholder {
  return { name: own.name, rect: null, style: noStyle(), prefix: "" };
}

/** Whether a placeholder of a layout sets something that its theme could give it, its place too. */
export function hasOwn(own: Placeholder, base: Placeholder | null): boolean {
  return Boolean(base?.rect) && (own.rect !== null || own.prefix !== "" || Object.values(own.style).some((one) => (Array.isArray(one) ? one.length > 0 : one !== null)));
}

/** The placeholders the slides of a layout or a theme have, with where each stands. */
export function placeholdersOf(model: Presentation | null, design: Container | null): { name: string; rect: Rect }[] {
  if (!model || !design) return [];
  const layout = design.type === "Layout" ? model.layouts.find((one) => one.name === design.value) : undefined;
  const themeName = design.type === "Theme" ? design.value : layout?.theme;
  const theme = model.themes.find((one) => one.name === themeName);
  const placeholders = (layout ?? theme)?.placeholders ?? [];
  // A placeholder of a layout with no rectangle stands where its theme's of the same kind does.
  return placeholders.flatMap(({ name, rect }) => {
    const where = rect ?? baseOf(theme, name)?.rect ?? null;
    return where ? [{ name, rect: where }] : [];
  });
}

/** Whether a text box of a slide is not where the layout of the slide puts it: it was moved by hand. */
export function isOffLayout(model: Presentation | null, slide: Slide): boolean {
  const name = slide.attrs.layout;
  if (!model || name === null) return false;
  const design: Container = { type: model.layouts.some((one) => one.name === name) ? "Layout" : "Theme", value: name };
  const places = placeholdersOf(model, design);
  // As close as the session takes for the same place (`edit/follow.rs`).
  const apart = (one: number, other: number) => Math.abs(one - other) >= 0.1;
  return slide.elements.some(({ kind, attrs }) => {
    const place = kind.type === "Text" ? places.find((one) => one.name === kind.value.placeholder)?.rect : undefined;
    if (!place) return false;
    const { x, y, width, height } = attrs.rect;
    return apart(x, place.x) || apart(y, place.y) || apart(width, place.width) || apart(height, place.height);
  });
}

/** A layout or a theme with one placeholder more, of a kind, in the middle of the slide. */
export function withPlaceholder<T extends SlideLayout | Theme>(design: T, kind: PlaceholderKind, size: Size): T {
  const taken = new Set(design.placeholders.map((one) => one.name));
  let name: string = kind;
  for (let number = 2; taken.has(name); number += 1) name = `${kind}${number}`;
  const height = kind === "body" ? size.height / 2 : size.height / 6;
  const rect = { x: size.width / 10, y: (size.height - height) / 2, width: (size.width * 8) / 10, height };
  const placeholder: Placeholder = { name, rect, style: noStyle(), prefix: "" };
  return { ...design, placeholders: [...design.placeholders, placeholder] };
}

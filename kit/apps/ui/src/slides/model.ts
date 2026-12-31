// Finding things in the presentation the session sent whole (`SlidesModel`): an
// element by its id, the slide it is on.

import type { Container } from "../wire/Container";
import type { Element } from "../wire/Element";
import type { SlideLayout } from "../wire/SlideLayout";
import type { Theme } from "../wire/Theme";
import type { ElementId } from "../wire/ElementId";
import type { SlidesModel } from "../wire/SlidesModel";
import { known, say } from "../words/words";
import type { Rect } from "../wire/Rect";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import { hexOf } from "../document/fields";
import { onPage } from "./geometry";
import { kindOf } from "./placeholders";

/** An element among some, those inside groups too; `null` when it is not there. */
export function findIn(elements: readonly Element[], id: ElementId): Element | null {
  for (const element of elements) {
    if (element.id === id) return element;
    if (element.kind.type === "Group") {
      const inside = findIn(element.kind.value.elements, id);
      if (inside) return inside;
    }
  }
  return null;
}

/** An element of a slide, a layout or a theme of a presentation; `null` when none has it. */
export function findElement(presentation: SlidesModel | null, id: ElementId): Element | null {
  const all = [...(presentation?.slides ?? []), ...(presentation?.layouts ?? []), ...(presentation?.themes ?? [])];
  for (const holder of all) {
    const found = findIn(holder.elements, id);
    if (found) return found;
  }
  return null;
}

/**
 * The rectangle on the page of the group an element is in: its own is in fractions of that
 * one. `null` for an element in no group.
 */
export function groupRect(presentation: SlidesModel | null, id: ElementId): Rect | null {
  /** The same among some elements, whose own group stands at a rectangle. */
  const among = (elements: readonly Element[], around: Rect | null): Rect | null | undefined => {
    for (const element of elements) {
      if (element.id === id) return around;
      if (element.kind.type !== "Group") continue;
      const rect = around ? onPage(element.attrs.rect, around) : element.attrs.rect;
      const inside = among(element.kind.value.elements, rect);
      if (inside !== undefined) return inside;
    }
    return undefined;
  };
  const all = [...(presentation?.slides ?? []), ...(presentation?.layouts ?? []), ...(presentation?.themes ?? [])];
  for (const holder of all) {
    const found = among(holder.elements, null);
    if (found !== undefined) return found;
  }
  return null;
}

/** The layout or the theme a container names; `null` for a slide, a group, or one not there. */
export function findDesign(presentation: SlidesModel | null, container: Container | null): SlideLayout | Theme | null {
  if (container?.type === "Layout") return presentation?.layouts.find((layout) => layout.name === container.value) ?? null;
  if (container?.type === "Theme") return presentation?.themes.find((theme) => theme.name === container.value) ?? null;
  return null;
}

/** A slide of a presentation by its id; `null` when it has none such. */
export function findSlide(presentation: SlidesModel | null, id: SlideId | null): Slide | null {
  return presentation?.slides.find((slide) => slide.id === id) ?? null;
}

/** A layout as the person reads it: those of a new presentation have a name in every language, until they are renamed. */
export function layoutName(name: string): string {
  const text = `slideLayout.${name}`;
  return known(text) ? say(text) : name;
}

/** The names a slide can take its style from: the layouts, then the themes. */
export function layoutNames(presentation: SlidesModel | null): string[] {
  if (!presentation) return [];
  return [...presentation.layouts.map((layout) => layout.name), ...presentation.themes.map((theme) => theme.name)];
}

/**
 * What the slide's **Layout** offers: the layouts. A theme used as a layout looks like one of
 * them, so it is offered only when a slide has it already, or when no layout belongs to it.
 */
export function layoutChoices(presentation: SlidesModel | null, used: string | null): string[] {
  const { layouts = [], themes = [] } = presentation ?? {};
  const alone = themes.filter(({ name }) => name === used || !layouts.some((layout) => layout.theme === name));
  return [...layouts, ...alone].map(({ name }) => name);
}

/**
 * The layout or the theme to edit first: the one a slide uses (its layout names a
 * layout, or a theme used as one), else the first layout, else the first theme.
 */
export function designToEdit(model: SlidesModel | null, used: string | null): Container | null {
  if (!model) return null;
  if (used !== null && model.layouts.some((layout) => layout.name === used)) return { type: "Layout", value: used };
  if (used !== null && model.themes.some((theme) => theme.name === used)) return { type: "Theme", value: used };
  const layout = model.layouts[0];
  if (layout) return { type: "Layout", value: layout.name };
  const theme = model.themes[0];
  return theme ? { type: "Theme", value: theme.name } : null;
}

/** A name no layout and no theme has: `name`, else "name 2", "name 3"… */
export function freeName(model: SlidesModel | null, name: string): string {
  const taken = new Set(layoutNames(model));
  let free = name;
  for (let number = 2; taken.has(free); number += 1) free = `${name} ${number}`;
  return free;
}

/** Whether a layout has a place of a kind (`body2` is a `body`). */
function hasPlace(layout: SlideLayout, kind: string): boolean {
  return layout.placeholders.some((place) => kindOf(place.name) === kind);
}

/**
 * The layout a slide added after another takes: the same one, except after a slide that
 * opens something (a title slide, the start of a section: a title and a subtitle, no text),
 * which is rarely followed by another. Then it is the first layout with a title and a text.
 */
export function layoutAfter(model: SlidesModel | null, slide: SlideId | null): string | null {
  const used = findSlide(model, slide)?.attrs.layout ?? null;
  const layout = model?.layouts.find((one) => one.name === used);
  if (!model || (layout && !(hasPlace(layout, "subtitle") && !hasPlace(layout, "body")))) return used;
  // On a slide without a layout, one was perhaps made so on purpose: the next is alike.
  if (!layout && slide !== null) return used;
  return model.layouts.find((one) => hasPlace(one, "title") && hasPlace(one, "body"))?.name ?? used;
}

/** The colors of a theme, to show it by: its text, its accent, what is quiet, its palette; each once. */
export function shownColors(theme: Theme): string[] {
  const { color, accent, quiet, palette } = theme.style;
  return [...new Set([color, accent, quiet, ...palette].filter((one) => one !== null).map(hexOf))];
}

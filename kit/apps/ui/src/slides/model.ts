// Finding things in the presentation the session sent whole (`SlidesModel`): an
// element by its id, the slide it is on.

import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";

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

/** An element of a slide of a presentation; `null` when no slide has it. */
export function findElement(presentation: Presentation | null, id: ElementId): Element | null {
  for (const slide of presentation?.slides ?? []) {
    const found = findIn(slide.elements, id);
    if (found) return found;
  }
  return null;
}

/** A slide of a presentation by its id; `null` when it has none such. */
export function findSlide(presentation: Presentation | null, id: SlideId | null): Slide | null {
  return presentation?.slides.find((slide) => slide.id === id) ?? null;
}

/** The names a slide can take its look from: the layouts, then the themes. */
export function layoutNames(presentation: Presentation | null): string[] {
  if (!presentation) return [];
  return [...presentation.layouts.map((layout) => layout.name), ...presentation.themes.map((theme) => theme.name)];
}

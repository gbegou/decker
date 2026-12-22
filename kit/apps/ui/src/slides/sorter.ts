// The maths of the sorter: where slides dragged in the strip of thumbnails land, and
// where the menu of a slide opens.

import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";

/**
 * The gap a drag ends in, from the middles of the thumbnails (top to bottom) and the
 * height of the pointer: 0 is before the first slide, `middles.length` after the last.
 */
export function gapAt(middles: readonly number[], y: number): number {
  const after = middles.findIndex((middle) => y < middle);
  return after < 0 ? middles.length : after;
}

/**
 * The rank to send with `MoveSlides` for slides dropped in a gap: the rank the first of
 * them takes once they are out of the list (the session's meaning of `to`).
 */
export function moveTarget(order: readonly SlideId[], moving: readonly SlideId[], gap: number): number {
  return gap - order.slice(0, gap).filter((slide) => moving.includes(slide)).length;
}

/** Whether a move to that rank changes the order: dropping slides where they are does not. */
export function movesAnything(order: readonly SlideId[], moving: readonly SlideId[], to: number): boolean {
  const others = order.filter((slide) => !moving.includes(slide));
  const ranked = moving.slice().sort((a, b) => order.indexOf(a) - order.indexOf(b));
  others.splice(to, 0, ...ranked);
  return others.some((slide, rank) => slide !== order[rank]);
}

/** A place or a size on the screen, in pixels. */
interface Size {
  width: number;
  height: number;
}

/**
 * Where a menu opened at (x, y) is drawn: there, or moved left or up as little as
 * needed for all of it to be inside the window (`room`), never past its top left.
 */
export function menuAt(x: number, y: number, menu: Size, room: Size): { x: number; y: number } {
  return {
    x: Math.max(0, Math.min(x, room.width - menu.width)),
    y: Math.max(0, Math.min(y, room.height - menu.height)),
  };
}

/** A section of the talk: the slides from the one that starts it to the next section. */
export interface Section {
  name: string;
  /** The slide that starts it. */
  first: SlideId;
  /** All its slides, in order. */
  slides: SlideId[];
}

/** The sections of a presentation, in order. Slides before the first are in none. */
export function sectionsOf(slides: readonly Pick<Slide, "id" | "attrs">[]): Section[] {
  const sections: Section[] = [];
  for (const { id, attrs } of slides) {
    if (attrs.section !== null) sections.push({ name: attrs.section, first: id, slides: [] });
    sections.at(-1)?.slides.push(id);
  }
  return sections;
}

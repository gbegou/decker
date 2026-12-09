// Presenting: the slides at each click, in order, and the builds that make the clicks.
//
// A slide has as many clicks as its last build asks for: an element that appears at
// the second click makes the slide shown three times (as it first appears, then at
// clicks 1 and 2). Hidden slides are left out when presenting.

import type { Element } from "../wire/Element";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { Step } from "../wire/Step";

/** One thing shown while presenting: a slide at a click (0 is how it first appears). */
export interface Moment {
  slide: SlideId;
  click: number;
}

/** The last click of an element's builds, those of the elements of a group with them. */
function lastClickOf(element: Element): number {
  const own = Math.max(0, ...element.attrs.steps.map((step) => step.at));
  if (element.kind.type !== "Group") return own;
  return Math.max(own, ...element.kind.value.elements.map(lastClickOf));
}

/** How many clicks a slide has: the last click any of its builds happens at. */
export function clicksOf(slide: Slide): number {
  return Math.max(0, ...slide.elements.map(lastClickOf));
}

/** Every moment of a presentation, in the order a presenter goes through them. */
export function momentsOf(presentation: Presentation): Moment[] {
  const moments: Moment[] = [];
  for (const slide of presentation.slides) {
    if (slide.attrs.hidden) continue;
    for (let click = 0; click <= clicksOf(slide); click++) moments.push({ slide: slide.id, click });
  }
  return moments;
}

/**
 * The rank of the moment to start presenting from: the first click of a slide (the one
 * shown in the editor), or the very first moment when that slide is hidden or unknown.
 */
export function startAt(moments: readonly Moment[], slide: SlideId | null): number {
  const found = moments.findIndex((moment) => moment.slide === slide);
  return found < 0 ? 0 : found;
}

/** What a key asks while presenting. */
export type PresentKey = "next" | "previous" | "first" | "last" | "leave";

/** What a key pressed while presenting asks for; `null` for other keys. */
export function presentKey(key: string): PresentKey | null {
  switch (key) {
    case "ArrowRight":
    case "ArrowDown":
    case "PageDown":
    case " ":
    case "Enter":
      return "next";
    case "ArrowLeft":
    case "ArrowUp":
    case "PageUp":
    case "Backspace":
      return "previous";
    case "Home":
      return "first";
    case "End":
      return "last";
    case "Escape":
      return "leave";
    default:
      return null;
  }
}

/** The rank of the moment after a key, kept within the presentation. */
export function stepped(rank: number, key: "next" | "previous" | "first" | "last", count: number): number {
  if (count === 0) return 0;
  if (key === "first") return 0;
  if (key === "last") return count - 1;
  return Math.min(Math.max(rank + (key === "next" ? 1 : -1), 0), count - 1);
}

/** A step that shows or hides an element at a click, at once or fading in. */
function visibility(at: number, opacity: number, duration: number): Step {
  const changes = { rect: null, rotation: null, opacity, fill: null, color: null };
  return { at, changes, duration, delay: 0, easing: "EaseInOut", trigger: "With", order: 0 };
}

/**
 * The two builds that make an element appear at a click: hidden at 0 (as the slide
 * first appears), fading in at the click. Sent as two `AddStep` commands.
 */
export function appearSteps(at: number): [Step, Step] {
  return [visibility(0, 0, 0), visibility(at, 1, 0.3)];
}

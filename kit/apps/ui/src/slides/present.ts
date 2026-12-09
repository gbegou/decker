// Presenting: the slides at each click, in order, and the builds that make the clicks.
//
// A slide has as many clicks as its last build asks for: an element that appears at
// the second click makes the slide shown three times (as it first appears, then at
// clicks 1 and 2). Only the slides of the talk are presented (see `visibility.ts`).
//
// Stage's present mode uses the moments and the keys; decker Talk adds what the
// presenter's window needs: where a moment is ("slide 2 of 5, click 1 of 2"), the moment
// that comes next, a jump to a slide by its number, the keys of a speaker (B for a
// black screen, digits and Enter to jump), how a slide comes in, and its videos.

import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Presentation } from "../wire/Presentation";
import type { Rect } from "../wire/Rect";
import type { SessionId } from "../wire/SessionId";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { Step } from "../wire/Step";
import type { Video } from "../wire/Video";
import { isIn } from "./visibility";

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
    if (!isIn(slide.attrs.visibility, "Talk")) continue;
    for (let click = 0; click <= clicksOf(slide); click++) moments.push({ slide: slide.id, click });
  }
  return moments;
}

/**
 * The rank of the moment to start presenting from: the first click of a slide (the one
 * shown in the editor), or the very first moment when that slide is not in the talk or unknown.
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

/** The moment after a rank: the next click of the slide, or the next slide; `null` after the last. */
export function nextMoment(moments: readonly Moment[], rank: number): Moment | null {
  return moments[rank + 1] ?? null;
}

/** The slides presented, in order: those of the talk. */
export function presentedSlides(moments: readonly Moment[]): SlideId[] {
  const slides: SlideId[] = [];
  for (const moment of moments) if (slides.at(-1) !== moment.slide) slides.push(moment.slide);
  return slides;
}

/** Where a moment is, as the presenter reads it. Numbers count the slides presented, from 1. */
export interface Place {
  /** The number of its slide. */
  number: number;
  /** How many slides are presented. */
  count: number;
  /** Its click: 0 is the slide as it first appears. */
  click: number;
  /** How many clicks its slide has. */
  clicks: number;
}

/** Where the moment of a rank is; `null` when there is no such moment. */
export function placeOf(moments: readonly Moment[], rank: number): Place | null {
  const moment = moments[rank];
  if (!moment) return null;
  const slides = presentedSlides(moments);
  const clicks = moments.filter((other) => other.slide === moment.slide).length - 1;
  return {
    number: slides.indexOf(moment.slide) + 1,
    count: slides.length,
    click: moment.click,
    clicks,
  };
}

/** The rank of the first moment of the slide of a number (from 1); `null` when there is none such. */
export function rankOfNumber(moments: readonly Moment[], number: number): number | null {
  const slide = presentedSlides(moments)[number - 1];
  return slide === undefined ? null : startAt(moments, slide);
}

/**
 * What a key asks of decker Talk: what it asks in present mode, and also a black
 * screen (B, or the full stop of a clicker), a jump to the slide whose number was typed
 * (Enter after digits), or only a digit typed (`typing`).
 */
export type TalkKey = PresentKey | "black" | "jump" | "typing";

/** A key read by decker Talk: what it asks, and the digits typed so far. */
export interface Typed {
  key: TalkKey | null;
  digits: string;
}

/**
 * What a key asks of decker Talk, given the digits typed before it. Digits are kept
 * until Enter jumps to that slide; Backspace takes one back and Escape drops them, so
 * a mistyped number does not end the presentation. Any other key drops them too.
 */
export function talkKey(key: string, digits: string): Typed {
  if (/^[0-9]$/.test(key)) return { key: "typing", digits: digits + key };
  if (digits !== "") {
    if (key === "Enter") return { key: "jump", digits };
    if (key === "Backspace") return { key: "typing", digits: digits.slice(0, -1) };
    if (key === "Escape") return { key: "typing", digits: "" };
  }
  if (key === "b" || key === "B" || key === ".") return { key: "black", digits: "" };
  return { key: presentKey(key), digits: "" };
}

/** The number of a slide typed as digits; `null` when it is not a number of one. */
export function jumpNumber(digits: string): number | null {
  const number = Number.parseInt(digits, 10);
  return Number.isInteger(number) && number > 0 ? number : null;
}

/**
 * How the audience sees a slide (or a click) come in: at once (`cut`), fading in over
 * the one before, or pushing it out to the left from the right (`push`), over some
 * seconds. A transition of no time is a cut.
 */
export interface Coming {
  effect: "cut" | "fade" | "push";
  /** How long it takes, in seconds. */
  seconds: number;
}

/** How a slide comes in when presented. */
export function comingOf(slide: Slide | null): Coming {
  const transition = slide?.attrs.transition;
  if (!transition || transition.effect === "Cut" || transition.duration <= 0) return { effect: "cut", seconds: 0 };
  return {
    effect: transition.effect === "Push" ? "push" : "fade",
    seconds: transition.duration,
  };
}

/** The builds of an element and of the elements of its groups. */
function stepsOf(element: Element): Step[] {
  if (element.kind.type !== "Group") return element.attrs.steps;
  return [...element.attrs.steps, ...element.kind.value.elements.flatMap(stepsOf)];
}

/**
 * How a click comes in on the same slide: its builds play. The page of the click fades
 * in over the page before for as long as the builds of that click take (their delay
 * and duration); a click whose builds take no time shows at once. An element that
 * moves is seen to fade from its old place to its new one, not to glide: the window
 * has the pages of the clicks, not the elements.
 */
export function clickComingOf(slide: Slide | null, click: number): Coming {
  const steps = (slide?.elements ?? []).flatMap(stepsOf).filter((step) => step.at === click);
  const seconds = Math.max(0, ...steps.map((step) => step.delay + step.duration));
  return seconds > 0 ? { effect: "fade", seconds } : { effect: "cut", seconds: 0 };
}

/** A video of a slide that shows at a click, with where it is on the slide. */
export interface Showing {
  /** The element. */
  element: ElementId;
  /** The video. */
  video: Video;
  /** Its rectangle at that click, in points from the top left corner of the slide. */
  rect: Rect;
  /** How far it is turned clockwise about the middle of `rect`, in degrees (by its groups). */
  rotation: number;
}

/** Where an element is at a click, and whether it is seen then: `Look::at` of the Rust side. */
function lookAt(element: Element, click: number): { rect: Rect; rotation: number; seen: boolean } {
  let [rect, rotation, opacity] = [element.attrs.rect, element.attrs.rotation, 1];
  for (const step of element.attrs.steps.filter((one) => one.at <= click)) {
    rect = step.changes.rect ?? rect;
    rotation = step.changes.rotation ?? rotation;
    opacity = step.changes.opacity ?? opacity;
  }
  return { rect, rotation, seen: opacity > 0 };
}

/**
 * Where an element inside a group is on the slide: its rectangle is given in fractions
 * of the group's, and it is turned with the group about the group's middle (as
 * `frames.rs` places it on the Rust side).
 */
export function placedIn(inner: Rect, group: Rect, turn: number): Rect {
  const [width, height] = [inner.width * group.width, inner.height * group.height];
  const middle = {
    x: group.x + (inner.x + inner.width / 2) * group.width,
    y: group.y + (inner.y + inner.height / 2) * group.height,
  };
  const [cx, cy] = [group.x + group.width / 2, group.y + group.height / 2];
  const angle = (turn * Math.PI) / 180;
  const [dx, dy] = [middle.x - cx, middle.y - cy];
  const x = cx + dx * Math.cos(angle) - dy * Math.sin(angle);
  const y = cy + dx * Math.sin(angle) + dy * Math.cos(angle);
  return { x: x - width / 2, y: y - height / 2, width, height };
}

/**
 * The videos of a slide that show at a click (an element hidden by its builds does
 * not, nor one in a group hidden then), with their rectangles then, those inside
 * groups too.
 */
export function videosAt(slide: Slide | null, click: number): Showing[] {
  const showing: Showing[] = [];
  const visit = (elements: readonly Element[], group: { rect: Rect; rotation: number } | null) => {
    for (const element of elements) {
      const look = lookAt(element, click);
      if (!look.seen) continue;
      const rect = group ? placedIn(look.rect, group.rect, group.rotation) : look.rect;
      const rotation = (group?.rotation ?? 0) + look.rotation;
      if (element.kind.type === "Video")
        showing.push({
          element: element.id,
          video: element.kind.value,
          rect,
          rotation,
        });
      if (element.kind.type === "Group") visit(element.kind.value.elements, { rect, rotation });
    }
  };
  visit(slide?.elements ?? [], null);
  return showing;
}

/** A step that shows or hides an element at a click, at once or fading in. */
function visibility(at: number, opacity: number, duration: number): Step {
  const changes = {
    rect: null,
    rotation: null,
    opacity,
    fill: null,
    color: null,
  };
  return {
    at,
    changes,
    duration,
    delay: 0,
    easing: "EaseInOut",
    trigger: "With",
    order: 0,
  };
}

/**
 * The two builds that make an element appear at a click: hidden at 0 (as the slide
 * first appears), fading in at the click. Sent as two `AddStep` commands.
 */
export function appearSteps(at: number): [Step, Step] {
  return [visibility(0, 0, 0), visibility(at, 1, 0.3)];
}

/**
 * The address `decker serve` gives a file of an open presentation from: on the port of
 * its web socket, `/media/<session>/<path inside the folder>`, each part of the path
 * escaped. It gives only the files inside the presentation's folder.
 */
export function mediaAddress(port: string, session: SessionId, source: string): string {
  const path = source.split("/").map(encodeURIComponent).join("/");
  return `http://127.0.0.1:${port}/media/${session}/${path}`;
}

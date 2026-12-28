// How a click of a slide plays: which elements change, when each change starts, how long it
// takes, and how every element looks at any instant of it. The windows that play a slide
// (decker Talk, Stage's present mode and its builds preview) all read it from here, so a
// build plays the same everywhere.
//
// An appearance is what `Appearance::at` gives in decker-slides (animation.rs): the steps of an
// element up to a click, made in the order of their clicks. The start of a step among
// those of its click: the steps are taken in their order (`order`, then the order of the
// elements, back to front); the first starts on the click; a step "with" the one before
// starts with it, a step "after" it starts when it ends; each then waits its own delay.
//
// An element is drawn as pictures, one for each of its *states* (its size, its colors,
// the parts revealed: see layers.rs in decker-typeset). Its place, rotation and opacity are
// worked out here for the picture to be put at; when the state changes too, the new
// picture comes in over the old one (`mixed`).
//
// Rather than asking the browser to join a start and an end with an easing of its own,
// the appearances are worked out sixty times a second (`frameAt`) and the browser only joins
// these. So steps that overlap on one element, each at its own pace, simply add up, and
// what a test checks at an instant is what is seen then.

import type { Easing } from "../wire/Easing";
import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Paint } from "../wire/Paint";
import type { Rect } from "../wire/Rect";
import type { Slide } from "../wire/Slide";
import type { Step } from "../wire/Step";

/** How long a part that is revealed (a paragraph, a row) takes to come, in seconds: as in reveal.rs. */
export const REVEAL_SECONDS = 0.3;
/** How many looks are worked out for each second of a click. */
const FRAMES_A_SECOND = 60;
/** At most so many for a click, however long it is. */
const MOST_FRAMES = 600;

/** How an element looks at a click (as `Appearance` in decker-slides). */
export interface Appearance {
  rect: Rect;
  rotation: number;
  opacity: number;
  fill: Paint | null;
  color: Paint | null;
}

/** An appearance with the changes of a step made to it. */
function changed(appearance: Appearance, changes: Step["changes"]): Appearance {
  return {
    rect: changes.rect ?? appearance.rect,
    rotation: changes.rotation ?? appearance.rotation,
    opacity: changes.opacity ?? appearance.opacity,
    fill: changes.fill ?? appearance.fill,
    color: changes.color ?? appearance.color,
  };
}

/** How an element looks at a click: its own place, with the changes of its steps up to the click. */
export function appearanceAt(element: Element, click: number): Appearance {
  const own: Appearance = { rect: element.attrs.rect, rotation: element.attrs.rotation, opacity: 1, fill: null, color: null };
  // `sort` keeps the order of steps of one click.
  const reached = element.attrs.steps.filter((step) => step.at <= click).sort((a, b) => a.at - b.at);
  return reached.reduce((appearance, step) => changed(appearance, step.changes), own);
}

/** How many parts an element is revealed in; 0 when it comes whole (`Element::reveal_parts`). */
export function revealParts(element: Element): number {
  const reveal = element.attrs.reveal;
  const kind = element.kind;
  if (!reveal) return 0;
  if (reveal.by.type === "Paragraphs" && (kind.type === "Text" || kind.type === "Shape")) return kind.value.body.paragraphs.length;
  if (reveal.by.type === "Rows" && kind.type === "Table") return Math.max(0, kind.value.table.rows.length - kind.value.table.header_rows);
  if (reveal.by.type === "Columns" && kind.type === "Table") return kind.value.table.columns.length;
  if (reveal.by.type === "Steps" && kind.type === "Typst") return reveal.by.value;
  return 0;
}

/** The click each part of an element comes at (`Element::reveal_clicks`); none when it comes whole. */
export function revealClicks(element: Element): number[] {
  const { kind, attrs: { reveal } } = element;
  const text = reveal?.by.type === "Paragraphs" && (kind.type === "Text" || kind.type === "Shape") ? kind.value.body.paragraphs : [];
  const clicks: number[] = [];
  for (let part = 0; reveal && part < revealParts(element); part += 1) {
    const before = clicks.at(-1);
    const own = text[part]?.click;
    clicks.push(own != null ? Math.max(own, before ?? 0) : before === undefined ? reveal.from : before + 1);
  }
  return clicks;
}

/** The click the last build of an element happens at, those of the elements of a group with them. */
export function lastClickOf(element: Element): number {
  const revealed = revealClicks(element).at(-1) ?? 0;
  const own = Math.max(0, revealed, ...element.attrs.steps.map((step) => step.at));
  if (element.kind.type !== "Group") return own;
  return Math.max(own, ...element.kind.value.elements.map(lastClickOf));
}

/** One change playing at a click: a step of an element, or a part of it that comes. */
export interface Play {
  element: ElementId;
  /** What it changes; `null` when only what the element draws changes (a part comes, or a group's own elements change). */
  changes: Step["changes"] | null;
  /** When it starts after the click, in seconds. */
  start: number;
  /** How long it takes, in seconds. */
  duration: number;
  easing: Easing;
}

/** The steps of a click, each with its element, in the order they play. */
function stepsAt(slide: Slide, click: number): { element: Element; step: Step; rank: number }[] {
  const all = slide.elements.flatMap((element, rank) =>
    element.attrs.steps.filter((step) => step.at === click).map((step) => ({ element, step, rank })),
  );
  return all.sort((a, b) => a.step.order - b.step.order || a.rank - b.rank);
}

/** How long the builds inside a group take at a click; 0 when none is at that click. */
function insideLength(element: Element, click: number): number {
  if (element.kind.type !== "Group") return 0;
  const lengths = element.kind.value.elements.map((child) => {
    const steps = child.attrs.steps.filter((step) => step.at === click).map((step) => step.delay + step.duration);
    return Math.max(partComes(child, click) ? REVEAL_SECONDS : 0, insideLength(child, click), ...steps);
  });
  return Math.max(0, ...lengths);
}

/** Whether a part of an element comes at a click. */
function partComes(element: Element, click: number): boolean {
  return revealClicks(element).includes(click);
}

/**
 * What plays at a click of a slide (its elements at the top: a group moves whole), in the
 * order they start. Click 0 has nothing: the slide comes in as it is.
 */
export function playsOf(slide: Slide, click: number): Play[] {
  if (click <= 0) return [];
  const plays: Play[] = [];
  // `begin` is when the step before started, `end` when the last to end does.
  let [begin, end] = [0, 0];
  for (const [index, { element, step }] of stepsAt(slide, click).entries()) {
    const after = index > 0 && step.trigger === "After";
    const start = (after ? end : begin) + step.delay;
    [begin, end] = [start, Math.max(end, start + step.duration)];
    plays.push({ element: element.id, changes: step.changes, start, duration: step.duration, easing: step.easing });
  }
  for (const element of slide.elements) {
    const inside = Math.max(partComes(element, click) ? REVEAL_SECONDS : 0, insideLength(element, click));
    if (inside > 0) plays.push({ element: element.id, changes: null, start: 0, duration: inside, easing: "EaseInOut" });
  }
  return plays.sort((a, b) => a.start - b.start);
}

/** How long the builds of a click take, in seconds. */
export function lengthOf(plays: readonly Play[]): number {
  return Math.max(0, ...plays.map((play) => play.start + play.duration));
}

/** How far a change has gone, from 0 to 1, when a share of its time has passed. */
export function eased(easing: Easing, share: number): number {
  const t = Math.min(1, Math.max(0, share));
  switch (easing) {
    case "Linear":
      return t;
    case "EaseIn":
      return t * t;
    case "EaseOut":
      return 1 - (1 - t) * (1 - t);
    default:
      return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
  }
}

/** An element at an instant of a click. */
export interface Frame {
  /** Where it is, how rotated and how visible. (Its colors are those of its pictures.) */
  appearance: Appearance;
  /** How much of the picture of the click is there over the picture of the click before, from 0 to 1. */
  mixed: number;
}

/** A number on its way from one value to another. */
const between = (from: number, to: number, share: number): number => from + (to - from) * share;

/** A rectangle on its way to another. */
function rectBetween(from: Rect, to: Rect, share: number): Rect {
  return {
    x: between(from.x, to.x, share),
    y: between(from.y, to.y, share),
    width: between(from.width, to.width, share),
    height: between(from.height, to.height, share),
  };
}

/** Whether a change asks for another picture of the element: anything but its place, rotation or opacity. */
function redraws(changes: Step["changes"] | null, before: Appearance): boolean {
  if (!changes || changes.fill || changes.color) return true;
  const rect = changes.rect;
  return rect !== null && (rect.width !== before.rect.width || rect.height !== before.rect.height);
}

/**
 * An element at an instant of a click, `seconds` after it: from its look at the click
 * before, each change up to then made as far as it has gone.
 */
export function frameAt(element: Element, click: number, plays: readonly Play[], seconds: number): Frame {
  const appearance = { ...appearanceAt(element, click - 1) };
  let mixed = 0;
  let redrawn = false;
  for (const play of plays.filter((one) => one.element === element.id)) {
    const share = play.duration > 0 ? (seconds - play.start) / play.duration : seconds >= play.start ? 1 : 0;
    const gone = eased(play.easing, share);
    if (redraws(play.changes, appearance)) {
      redrawn = true;
      mixed = Math.max(mixed, gone);
    }
    if (gone <= 0 || !play.changes) continue;
    if (play.changes.rect) appearance.rect = rectBetween(appearance.rect, play.changes.rect, gone);
    if (play.changes.rotation !== null) appearance.rotation = between(appearance.rotation, play.changes.rotation, gone);
    if (play.changes.opacity !== null) appearance.opacity = between(appearance.opacity, play.changes.opacity, gone);
  }
  return { appearance, mixed: redrawn ? mixed : 1 };
}

/** A click worked out, ready to play. */
export interface Playing {
  /** How long it takes, in seconds. */
  seconds: number;
  /** The instants of each element that changes, evenly spread from the click to its end. */
  frames: Map<ElementId, Frame[]>;
}

/** Works out a click of a slide: nothing to play for a click whose changes take no time. */
export function playingOf(slide: Slide, click: number): Playing {
  const plays = playsOf(slide, click);
  const seconds = lengthOf(plays);
  const frames = new Map<ElementId, Frame[]>();
  if (seconds <= 0) return { seconds: 0, frames };
  const count = Math.min(MOST_FRAMES, Math.max(2, Math.ceil(seconds * FRAMES_A_SECOND)));
  for (const element of slide.elements.filter((one) => plays.some((play) => play.element === one.id))) {
    const own = Array.from({ length: count + 1 }, (_, at) => frameAt(element, click, plays, (at / count) * seconds));
    frames.set(element.id, own);
  }
  return { seconds, frames };
}

/** Where an appearance puts an element on a slide of a size, as CSS values in percents of the slide. */
export interface Placed {
  left: string;
  top: string;
  width: string;
  height: string;
  transform: string;
  opacity: number;
}

/** Where an appearance puts a box (a video) on a slide of `size` points: its rectangle in percents of the slide, rotated about its center. */
export function placedAt(appearance: Appearance, size: { width: number; height: number }): Placed {
  const percent = (value: number, of: number) => `${of > 0 ? (value / of) * 100 : 0}%`;
  return {
    left: percent(appearance.rect.x, size.width),
    top: percent(appearance.rect.y, size.height),
    width: percent(appearance.rect.width, size.width),
    height: percent(appearance.rect.height, size.height),
    transform: `rotate(${appearance.rotation}deg)`,
    opacity: appearance.opacity,
  };
}

/**
 * The CSS transform that puts a picture at an appearance. The picture shows a box of `drawn`
 * points and stands with that box centered on the slide's top left corner; it is moved to
 * the appearance's center, rotated, and stretched to the appearance's size. `scale` is the pixels of a
 * point.
 */
export function transformTo(appearance: Appearance, drawn: { width: number; height: number }, scale: number): string {
  const { x, y, width, height } = appearance.rect;
  const stretch = (to: number, from: number) => (from > 0 ? to / from : 1);
  const [across, down] = [(x + width / 2) * scale, (y + height / 2) * scale];
  return `translate(${across}px, ${down}px) rotate(${appearance.rotation}deg) scale(${stretch(width, drawn.width)}, ${stretch(height, drawn.height)})`;
}

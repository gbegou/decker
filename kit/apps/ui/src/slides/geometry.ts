// The geometry of the canvas: where a click lands, where the handles are, what a drag
// does to a rectangle.
//
// Everything here is in points of the slide, from its top left corner, with y going
// down, as the session speaks. A rotation is in degrees, clockwise on screen, about
// the center of the rectangle (as `ElementFrame.rotation`). Nothing here knows of the
// screen: the canvas turns pixels into points before calling these functions.

import type { ElementFrame } from "../wire/ElementFrame";
import type { Point } from "../wire/Point";
import type { Rect } from "../wire/Rect";

/** A rectangle and how far it is rotated: what a frame has, and what a drag changes. */
export interface Rotated {
  /** The rectangle, before it is rotated. */
  rect: Rect;
  /** How far it is rotated clockwise about its center, in degrees. */
  rotation: number;
}

/** The center of a rectangle. */
export function centerOf(rect: Rect): Point {
  return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
}

/** A point rotated clockwise about a center by some degrees. */
export function rotated(point: Point, center: Point, degrees: number): Point {
  const angle = (degrees * Math.PI) / 180;
  const [dx, dy] = [point.x - center.x, point.y - center.y];
  return {
    x: center.x + dx * Math.cos(angle) - dy * Math.sin(angle),
    y: center.y + dx * Math.sin(angle) + dy * Math.cos(angle),
  };
}

/** Whether a point is inside a rotated rectangle. */
export function contains(frame: Rotated, point: Point): boolean {
  // The point is rotated back, so that the rectangle can be tested as if it were straight.
  const local = rotated(point, centerOf(frame.rect), -frame.rotation);
  const { x, y, width, height } = frame.rect;
  return local.x >= x && local.x <= x + width && local.y >= y && local.y <= y + height;
}

/**
 * The frame a click at a point selects: the frontmost element of the slide under it,
 * `null` when there is none. Elements inside a group are not chosen alone: the group's
 * own frame covers them, and a click selects the group whole.
 */
export function hitAt(frames: readonly ElementFrame[], point: Point): ElementFrame | null {
  // The frames come back to front: the last one that holds the point is in front.
  for (let rank = frames.length - 1; rank >= 0; rank--) {
    const frame = frames[rank]!;
    if (frame.group === null && contains(frame, point)) return frame;
  }
  return null;
}

/** The frontmost frame under a point inside a group, not a group itself; `null` when only the group is there. */
export function hitInside(frames: readonly ElementFrame[], group: ElementFrame, point: Point): ElementFrame | null {
  const inside = frames.filter((frame) => frame.group === group.element);
  for (const frame of inside.reverse()) {
    const isGroup = frames.some((one) => one.group === frame.element);
    const found = isGroup ? hitInside(frames, frame, point) : contains(frame, point) ? frame : null;
    if (found) return found;
  }
  return null;
}

/** The smallest rectangle that holds all the rectangles given (they must not be none). */
export function boundsOf(rects: readonly Rect[]): Rect {
  const left = Math.min(...rects.map((rect) => rect.x));
  const top = Math.min(...rects.map((rect) => rect.y));
  const right = Math.max(...rects.map((rect) => rect.x + rect.width));
  const bottom = Math.max(...rects.map((rect) => rect.y + rect.height));
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/** The straight rectangle around a rotated one: the box its four corners make on the page. */
export function outerBox(frame: Rotated): Rect {
  const center = centerOf(frame.rect);
  const { x, y, width, height } = frame.rect;
  const corners = [
    { x, y },
    { x: x + width, y },
    { x, y: y + height },
    { x: x + width, y: y + height },
  ].map((corner) => rotated(corner, center, frame.rotation));
  return boundsOf(corners.map((corner) => ({ ...corner, width: 0, height: 0 })));
}

/** The rectangle two points make, as the corners of a rubber band. */
export function rectBetween(one: Point, other: Point): Rect {
  return { x: Math.min(one.x, other.x), y: Math.min(one.y, other.y), width: Math.abs(other.x - one.x), height: Math.abs(other.y - one.y) };
}

/**
 * The elements of the slide (not those inside groups) a rubber band touches: those
 * whose box on the page meets the band, back to front.
 */
export function touchedBy(frames: readonly ElementFrame[], band: Rect): ElementFrame[] {
  return frames.filter((frame) => {
    if (frame.group !== null) return false;
    const box = outerBox(frame);
    return box.x <= band.x + band.width && band.x <= box.x + box.width && box.y <= band.y + band.height && band.y <= box.y + box.height;
  });
}

/** A handle of the frame of what is selected: a corner or the middle of a side, by compass. */
export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

/** The eight handles, clockwise from the top left corner. */
export const HANDLES: readonly Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

/**
 * Which sides a handle moves: -1 the left (or top) side, 1 the right (or bottom)
 * side, 0 neither, across then down.
 */
export function sidesOf(handle: Handle): [number, number] {
  const across = handle.includes("w") ? -1 : handle.includes("e") ? 1 : 0;
  const down = handle.includes("n") ? -1 : handle.includes("s") ? 1 : 0;
  return [across, down];
}

/** Where a handle is on a rectangle, before the rectangle is rotated. */
export function handlePoint(rect: Rect, handle: Handle): Point {
  const [across, down] = sidesOf(handle);
  return { x: rect.x + ((across + 1) / 2) * rect.width, y: rect.y + ((down + 1) / 2) * rect.height };
}

/** The handle on the other side of a handle: the one that stays put while it is dragged. */
export function oppositeOf(handle: Handle): Handle {
  return HANDLES[(HANDLES.indexOf(handle) + 4) % 8]!;
}

/**
 * Where the knob that rotates an element is: above the middle of its top side, `stem`
 * points away, rotated with the element.
 */
export function rotateKnob(frame: Rotated, stem: number): Point {
  const top = { x: frame.rect.x + frame.rect.width / 2, y: frame.rect.y - stem };
  return rotated(top, centerOf(frame.rect), frame.rotation);
}

/** Whether two points are within `reach` of each other. */
function near(one: Point, other: Point, reach: number): boolean {
  return Math.hypot(other.x - one.x, other.y - one.y) <= reach;
}

/** The handle of a frame within `reach` of a point, `null` when none is. */
export function handleAt(frame: Rotated, point: Point, reach: number): Handle | null {
  const center = centerOf(frame.rect);
  return HANDLES.find((handle) => near(rotated(handlePoint(frame.rect, handle), center, frame.rotation), point, reach)) ?? null;
}

/** Whether a point is within `reach` of the knob that rotates a frame, `stem` above it. */
export function onKnob(frame: Rotated, point: Point, reach: number, stem: number): boolean {
  return near(rotateKnob(frame, stem), point, reach);
}

/** A rectangle moved by an offset. */
export function moved(rect: Rect, dx: number, dy: number): Rect {
  return { ...rect, x: rect.x + dx, y: rect.y + dy };
}

/** How a resize is made. */
export interface Resizing {
  /** The proportions of the rectangle are kept (Shift on a corner). */
  keepRatio: boolean;
  /**
   * The smallest width and height it may get. A line may be flat: its minimum is 0,
   * and a side of zero length stays zero.
   */
  minimum: number;
}

/**
 * A straight rectangle after a handle is dragged by an offset: the sides the handle
 * holds follow, the others stay. No side crosses the one opposite.
 */
export function resized(rect: Rect, handle: Handle, dx: number, dy: number, how: Resizing): Rect {
  const [across, down] = sidesOf(handle);
  let [left, top, right, bottom] = [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height];
  if (across < 0) left += dx;
  if (across > 0) right += dx;
  if (down < 0) top += dy;
  if (down > 0) bottom += dy;
  if (how.keepRatio && across !== 0 && down !== 0 && rect.width > 0 && rect.height > 0) {
    const factor = Math.max((right - left) / rect.width, (bottom - top) / rect.height);
    if (across < 0) left = right - rect.width * factor;
    else right = left + rect.width * factor;
    if (down < 0) top = bottom - rect.height * factor;
    else bottom = top + rect.height * factor;
  }
  const [minWidth, minHeight] = [rect.width > 0 ? how.minimum : 0, rect.height > 0 ? how.minimum : 0];
  if (right - left < minWidth) {
    if (across < 0) left = right - minWidth;
    else right = left + minWidth;
  }
  if (bottom - top < minHeight) {
    if (down < 0) top = bottom - minHeight;
    else bottom = top + minHeight;
  }
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/**
 * A rotated rectangle after a handle is dragged by an offset given on the page. The
 * offset is turned into the rectangle's own directions, the rectangle is resized
 * there, then moved so that the handle opposite stays where it was on the page.
 */
export function resizedRotated(frame: Rotated, handle: Handle, dx: number, dy: number, how: Resizing): Rect {
  const local = rotated({ x: dx, y: dy }, { x: 0, y: 0 }, -frame.rotation);
  const after = resized(frame.rect, handle, local.x, local.y, how);
  const anchor = oppositeOf(handle);
  const before = rotated(handlePoint(frame.rect, anchor), centerOf(frame.rect), frame.rotation);
  const now = rotated(handlePoint(after, anchor), centerOf(after), frame.rotation);
  return moved(after, before.x - now.x, before.y - now.y);
}

/** A rectangle in fractions of a group, as it stands on the page, in points. */
export function onPage(rect: Rect, group: Rect): Rect {
  return {
    x: group.x + rect.x * group.width,
    y: group.y + rect.y * group.height,
    width: rect.width * group.width,
    height: rect.height * group.height,
  };
}

/**
 * A rectangle in fractions of a group after it was changed on the page. What was not changed keeps
 * its very number, so that a new width does not move the element by a rounding. Along a side of the
 * group without length nothing can change.
 */
export function inGroup(before: Rect, changed: Rect, group: Rect): Rect {
  const shown = onPage(before, group);
  const part = (side: keyof Rect, start: number, length: number): number =>
    changed[side] === shown[side] || length <= 0 ? before[side] : (changed[side] - start) / length;
  return {
    x: part("x", group.x, group.width),
    y: part("y", group.y, group.height),
    width: part("width", 0, group.width),
    height: part("height", 0, group.height),
  };
}

/**
 * The rectangles of several elements after the box around them is resized: each keeps
 * its place and size in proportion to the box.
 */
export function scaledInto(rects: readonly Rect[], from: Rect, to: Rect): Rect[] {
  const fx = from.width > 0 ? to.width / from.width : 1;
  const fy = from.height > 0 ? to.height / from.height : 1;
  return rects.map((rect) => ({
    x: to.x + (rect.x - from.x) * fx,
    y: to.y + (rect.y - from.y) * fy,
    width: rect.width * fx,
    height: rect.height * fy,
  }));
}

/**
 * The angle a rotated element takes when its knob is dragged to a point: 0 straight
 * up, clockwise, from 0 to 360. `steps` (Shift held) keeps to steps of 15°; otherwise
 * an angle within 3° of a quarter turn takes the quarter turn.
 */
export function angleAt(center: Point, point: Point, steps: boolean): number {
  let degrees = (Math.atan2(point.x - center.x, -(point.y - center.y)) * 180) / Math.PI;
  if (steps) degrees = Math.round(degrees / 15) * 15;
  else if (Math.abs(degrees - Math.round(degrees / 90) * 90) < 3) degrees = Math.round(degrees / 90) * 90;
  // `+ 0` turns -0 into 0, which reads better in a field.
  return ((degrees % 360) + 360) % 360 + 0;
}

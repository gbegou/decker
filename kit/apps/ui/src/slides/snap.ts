// Snapping: while an element is dragged, its sides and its middle are drawn to the
// sides and the middle of the slide and of the other elements, when they come near.
// The canvas shows a guide line where an element snapped.

import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { Rect } from "../wire/Rect";
import type { Size } from "../wire/Size";
import { sidesOf, type Handle } from "./geometry";

/** What a drag can snap to: lines across (x) and lines down (y), in points. */
export interface Targets {
  /** Vertical lines, by their x. */
  xs: number[];
  /** Horizontal lines, by their y. */
  ys: number[];
}

/** Where guides are drawn after a snap: the lines that were snapped to. */
export interface Guides {
  xs: number[];
  ys: number[];
}

/**
 * The lines a drag snaps to: the sides and the middle of the slide, and those of the
 * elements that are not being moved (straight ones only: a turned element's sides are
 * not along the axes).
 */
export function targetsOf(frames: readonly ElementFrame[], moving: readonly ElementId[], size: Size): Targets {
  const xs = [0, size.width / 2, size.width];
  const ys = [0, size.height / 2, size.height];
  for (const frame of frames) {
    if (frame.group !== null || frame.rotation !== 0 || moving.includes(frame.element)) continue;
    const { x, y, width, height } = frame.rect;
    xs.push(x, x + width / 2, x + width);
    ys.push(y, y + height / 2, y + height);
  }
  return { xs, ys };
}

/**
 * The offset that brings one of some lines onto the nearest target within `reach`, and
 * the target it lands on; an offset of 0 and no target when none is near.
 */
export function snapLines(lines: readonly number[], targets: readonly number[], reach: number): { by: number; at: number | null } {
  let best: { by: number; at: number | null } = { by: 0, at: null };
  let nearest = reach;
  for (const line of lines) {
    for (const target of targets) {
      const distance = Math.abs(target - line);
      if (distance < nearest) {
        nearest = distance;
        best = { by: target - line, at: target };
      }
    }
  }
  return best;
}

/**
 * A move by (dx, dy) of a box (what is dragged), snapped: its left side, middle or
 * right side to the nearest x target, and the same down. Gives the offset to use and
 * the guides to draw. A `reach` of 0 snaps nothing (Alt held).
 */
export function snapMove(box: Rect, dx: number, dy: number, targets: Targets, reach: number) {
  const across = snapLines([box.x + dx, box.x + box.width / 2 + dx, box.x + box.width + dx], targets.xs, reach);
  const down = snapLines([box.y + dy, box.y + box.height / 2 + dy, box.y + box.height + dy], targets.ys, reach);
  const guides: Guides = { xs: across.at === null ? [] : [across.at], ys: down.at === null ? [] : [down.at] };
  return { dx: dx + across.by, dy: dy + down.by, guides };
}

/**
 * A straight rectangle being resized by a handle, snapped: the sides the handle moves
 * go to the nearest target within reach. Gives the rectangle and the guides.
 */
export function snapResize(rect: Rect, handle: Handle, targets: Targets, reach: number): { rect: Rect; guides: Guides } {
  const [across, down] = sidesOf(handle);
  let [left, top, right, bottom] = [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height];
  const guides: Guides = { xs: [], ys: [] };
  if (across !== 0) {
    const snapped = snapLines([across < 0 ? left : right], targets.xs, reach);
    if (across < 0) left += snapped.by;
    else right += snapped.by;
    if (snapped.at !== null) guides.xs.push(snapped.at);
  }
  if (down !== 0) {
    const snapped = snapLines([down < 0 ? top : bottom], targets.ys, reach);
    if (down < 0) top += snapped.by;
    else bottom += snapped.by;
    if (snapped.at !== null) guides.ys.push(snapped.at);
  }
  return { rect: { x: left, y: top, width: right - left, height: bottom - top }, guides };
}

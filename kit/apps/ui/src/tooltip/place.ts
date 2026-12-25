// Where a tooltip goes, beside what it is about and inside the window.

import type { Room } from "../document/place";

/** The box of a control, in pixels of the window. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** What is left between the control and its tooltip, and between the tooltip and the edges of the window. */
const GAP = 6;

/** A place along one direction, moved so that `size` fits between the edges of a window `whole` long. */
const inside = (start: number, size: number, whole: number): number => Math.max(GAP, Math.min(start, whole - size - GAP));

/**
 * The corner of a tooltip: centered under the control, or over it when there is no room under.
 * With `beside` it goes to the right, or to the left when there is no room there: the entries of a
 * menu are one under the other, and a tooltip under one would hide the next.
 */
export function besideControl(control: Box, tip: Room, window: Room, beside = false): { left: number; top: number } {
  if (beside) {
    const right = control.right + GAP;
    const left = right + tip.width + GAP <= window.width ? right : control.left - GAP - tip.width;
    return { left: inside(left, tip.width, window.width), top: inside(control.top, tip.height, window.height) };
  }
  const under = control.bottom + GAP;
  const top = under + tip.height + GAP <= window.height ? under : control.top - GAP - tip.height;
  const centred = (control.left + control.right - tip.width) / 2;
  return { left: inside(centred, tip.width, window.width), top: inside(top, tip.height, window.height) };
}

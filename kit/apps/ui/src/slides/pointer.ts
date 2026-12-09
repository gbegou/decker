// The speaker's pointer in decker Talk: a red dot the audience sees where the speaker
// points on the slide of the presenter's view, while the pointer's key (L) is held or
// the pointer is turned on (a button of the presenter's bar).
//
// The place travels with the moment shown (`Presenting.pointer`), in thousandths of
// the slide's width and height, so the dot is at the same place of the slide on
// screens of any size.

import type { Pointer } from "../wire/Pointer";

/** A box on the screen, as `getBoundingClientRect` gives it. */
export interface ScreenBox {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The pointer at a place of the screen on a slide drawn in `box`; `null` outside the slide. */
export function pointerOn(x: number, y: number, box: ScreenBox): Pointer | null {
  if (box.width <= 0 || box.height <= 0) return null;
  const across = (x - box.left) / box.width;
  const down = (y - box.top) / box.height;
  if (across < 0 || across > 1 || down < 0 || down > 1) return null;
  return { x: Math.round(across * 1000), y: Math.round(down * 1000) };
}

/** The pointer the audience sees: where the speaker points, if the pointer is on. */
export function shownPointer(pointer: Pointer | null, on: boolean): Pointer | null {
  return on ? pointer : null;
}

/** Whether a key is the pointer's key, held to point. */
export function isPointerKey(key: string): boolean {
  return key === "l" || key === "L";
}

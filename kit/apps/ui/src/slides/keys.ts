// Which key means what on the canvas, while it has the keyboard and no text is being
// edited. The shortcuts with Control (copy, paste, undo) are the app's commands, not
// these: the app's registry hears them on the whole window.

import type { Pressed } from "../commands/shortcut";
import type { Point } from "../wire/Point";

/** What a key asks of the canvas. */
export type CanvasAction =
  /** Move the elements selected by an offset, in points. */
  | { type: "nudge"; by: Point }
  /** Delete the elements selected. */
  | { type: "delete" }
  /** Choose nothing on the slide any more. */
  | { type: "deselect" }
  /** Choose the next element of the slide, or the one before (`back`). */
  | { type: "next"; back: boolean }
  /** Show the next slide (1), or the one before (-1). */
  | { type: "turn"; by: 1 | -1 }
  /** Start typing in the text box selected. */
  | { type: "edit" }
  /** Type this character in the text of what is selected, or of the first box when nothing is. */
  | { type: "type" }
  /** Open the menu of what is selected. */
  | { type: "menu" };

/** How far an arrow moves what is selected, in points; with Shift, `BIG_STEP`. */
export const STEP = 1;
export const BIG_STEP = 10;

/** The offset of each arrow key, for one step. */
const ARROWS: Record<string, Point> = {
  ArrowLeft: { x: -1, y: 0 },
  ArrowRight: { x: 1, y: 0 },
  ArrowUp: { x: 0, y: -1 },
  ArrowDown: { x: 0, y: 1 },
};

/** What a key pressed on the canvas asks for; `null` when it asks for nothing here. */
export function canvasAction(pressed: Pressed): CanvasAction | null {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey) return null;
  const arrow = ARROWS[pressed.key];
  if (arrow) {
    const step = pressed.shiftKey ? BIG_STEP : STEP;
    return { type: "nudge", by: { x: arrow.x * step, y: arrow.y * step } };
  }
  switch (pressed.key) {
    case "Delete":
    case "Backspace":
      return { type: "delete" };
    case "PageDown":
      return { type: "turn", by: 1 };
    case "PageUp":
      return { type: "turn", by: -1 };
    case "Escape":
      return { type: "deselect" };
    case "Tab":
      return { type: "next", back: pressed.shiftKey };
    case "Enter":
    case "F2":
      return { type: "edit" };
    case "ContextMenu":
      return { type: "menu" };
    case "F10":
      return pressed.shiftKey ? { type: "menu" } : null;
    default:
      return Array.from(pressed.key).length === 1 && pressed.key !== " " ? { type: "type" } : null;
  }
}

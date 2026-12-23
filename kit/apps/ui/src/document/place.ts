// Where to put a small list (the offers after `@`) beside the caret, inside the window.

/** The line of the caret, in pixels of the window. */
export interface Line {
  left: number;
  top: number;
  bottom: number;
}

/** A width and a height, in pixels. */
export interface Room {
  width: number;
  height: number;
}

/**
 * The corner of a list for a caret: under its line when there is room, over it when there
 * is more room there; moved to the left when it would go past the right of the window.
 * `most` is the height it may take there: a longer list scrolls.
 */
export function besideLine(line: Line, list: Room, window: Room): { left: number; top: number; most: number } {
  const gap = 4;
  const below = window.height - line.bottom - 2 * gap;
  const above = line.top - 2 * gap;
  const under = list.height <= below || below >= above;
  const most = Math.max(under ? below : above, 0);
  const height = Math.min(list.height, most);
  const left = Math.max(gap, Math.min(line.left, window.width - list.width - gap));
  return { left, top: under ? line.bottom + gap : line.top - gap - height, most };
}

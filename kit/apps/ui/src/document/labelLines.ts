// Where each label of a margin is written, so that no two are on each other.

import type { LabelMark } from "../wire/LabelMark";

/** The height of a label in the margin, in pixels of the window. */
export const LINE = 14;

/** A label to write, and its top in pixels from the top of its page. */
export interface LabelLine {
  mark: LabelMark;
  top: number;
}

/**
 * The labels of a page, each beside what it names; one that would be on the label before it in the
 * same margin goes under it. `marks` are from the top; `scale` is the pixels of a point.
 */
export function labelLines(marks: readonly LabelMark[], page: number, scale: number): LabelLine[] {
  const free = { left: 0, right: 0 };
  return marks
    .filter((mark) => mark.page === page)
    .map((mark) => {
      const side = mark.right ? "right" : "left";
      const top = Math.max(mark.top * scale, free[side]);
      free[side] = top + LINE;
      return { mark, top };
    });
}

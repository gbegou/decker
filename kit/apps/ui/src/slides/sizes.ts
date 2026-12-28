// The sizes of slides one asks for by name, in points, and which of them a size is.

import type { Size } from "../wire/Size";

/** The sizes offered, the usual one first. */
export const SLIDE_SIZES = {
  wide: { width: 960, height: 540 },
  ten: { width: 960, height: 600 },
  standard: { width: 720, height: 540 },
  a4: { width: 842, height: 595 },
  poster: { width: 2384, height: 3370 },
} as const satisfies Record<string, Size>;

/** The name of a size offered. */
export type SlideSizeName = keyof typeof SLIDE_SIZES;

/** The names, in the order of the list. */
export const SIZE_NAMES = Object.keys(SLIDE_SIZES) as SlideSizeName[];

/** Which of the sizes offered a size is, to the point; `null` for another. */
export function sizeName(size: Size): SlideSizeName | null {
  const same = (one: number, other: number) => Math.abs(one - other) < 1;
  return SIZE_NAMES.find((name) => same(SLIDE_SIZES[name].width, size.width) && same(SLIDE_SIZES[name].height, size.height)) ?? null;
}

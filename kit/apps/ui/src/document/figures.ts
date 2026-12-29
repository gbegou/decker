// What the panel of a figure works out: the crop of a picture as its four fields give
// it, and a new panel of a figure.

import type { BlockKind } from "../wire/BlockKind";
import type { Crop } from "../wire/Crop";
import type { Picture } from "../wire/Picture";

/** The edges of a picture a crop cuts, in the order the panel shows them. */
export const SIDES = ["left", "top", "right", "bottom"] as const;

/** One edge of a picture. */
export type Side = (typeof SIDES)[number];

/**
 * A crop with one edge changed. A field left empty cuts nothing at that edge; a crop
 * that cuts nothing anywhere is no crop (`null`).
 */
export function cropWith(crop: Crop | null, side: Side, typed: string): Crop | null {
  const value = Number(typed);
  const points = typed.trim() === "" || !Number.isFinite(value) ? 0 : Math.max(value, 0);
  const changed: Crop = { ...(crop ?? { left: 0, bottom: 0, right: 0, top: 0 }), [side]: points };
  return SIDES.every((edge) => changed[edge] === 0) ? null : changed;
}

/** What a field of the crop shows: nothing for an edge that is not cut. */
export function cropField(crop: Crop | null, side: Side): string {
  const value = crop?.[side] ?? 0;
  return value === 0 ? "" : String(value);
}

/** What the field of a width shows: a percentage, nothing for a width decker chooses. */
export function percentOf(share: number | null): string {
  return share === null ? "" : String(Math.round(share * 100));
}

/** The width a field gives, from 5 to 100 %; `null`, left to decker, when it is empty. */
export function shareOf(typed: string): number | null {
  const percent = Number.parseFloat(typed);
  return Number.isFinite(percent) ? Math.min(Math.max(percent, 5), 100) / 100 : null;
}

/** A picture of a figure or a panel of one, with nothing said of it yet: a file of the document's folder. */
export function pictureOf(source: string): Picture {
  return { source, caption: [], label: null, alt: "", width: null, crop: null, credit: "Hidden" };
}

/** A new figure of one picture of the document's folder, with no caption yet. */
export function figureOf(source: string): BlockKind {
  return { type: "Figure", value: { pictures: [pictureOf(source)], caption: [], width: null } };
}

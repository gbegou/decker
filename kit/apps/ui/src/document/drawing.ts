// Drawings of a document: what the window needs to know of them, with no window.
//
// A drawing is a figure whose picture is a folder ending in `.drawing`, holding a
// presentation of one slide (see `decker_doc::Picture::is_drawing` on the Rust side).
// It is edited with the canvas of decker Stage, in a session of its own; these
// functions say which figure is one, what to put in the document for a new one, and
// the command that resizes the drawing's area.

import type { Block } from "../wire/Block";
import type { BlockId } from "../wire/BlockId";
import type { BlockKind } from "../wire/BlockKind";
import type { Selection } from "../wire/Selection";
import type { Settings } from "../wire/Settings";
import type { SlideCommand } from "../wire/SlideCommand";

/** The ending of the name of a drawing's folder. */
export const DRAWING_ENDING = ".drawing";

/** The smallest side of a drawing, in points (as `DRAWING_MIN_SIDE` on the Rust side). */
export const MIN_SIDE = 24;

/** The largest side of a drawing, in points: more than any page is wide or high. */
export const MAX_SIDE = 2000;

/** Whether a picture's path names a drawing: a folder whose name ends in `.drawing`. */
export function isDrawing(source: string): boolean {
  const name = source.replace(/\/+$/, "").split("/").pop() ?? "";
  return name.length > DRAWING_ENDING.length && name.endsWith(DRAWING_ENDING);
}

/** The drawing a block shows, when it is a figure with one (its first); `null` otherwise. */
export function drawingOf(block: Block | null): string | null {
  if (block?.kind.type !== "Figure") return null;
  return block.kind.value.pictures.find((picture) => isDrawing(picture.source))?.source ?? null;
}

/**
 * The block a selection may show a figure of: one selected whole, or the one whose
 * caption the caret is in (a new figure starts with the caret in its caption);
 * `null` otherwise, so that the block is not asked for at every letter of a paragraph.
 */
export function figureCandidate(selection: Selection | null | undefined): BlockId | null {
  if (selection?.type === "Block") return selection.value;
  if (selection?.type !== "Text") return null;
  const part = selection.value.focus.part.type;
  return part === "Caption" || part === "Picture" ? selection.value.focus.block : null;
}

/** The figure to put in the document for a drawing: as for a picture, with no caption yet. */
export function drawingFigure(source: string): BlockKind {
  const picture = { source, caption: [], label: null, alt: "", crop: null };
  return { type: "Figure", value: { pictures: [picture], caption: [], width: null } };
}

/** A side typed by the person, made whole and kept between the smallest and largest. */
export function side(typed: number): number | null {
  if (!Number.isFinite(typed)) return null;
  return Math.min(Math.max(Math.round(typed), MIN_SIDE), MAX_SIDE);
}

/**
 * The command that gives the drawing's area a new size, keeping the rest of its
 * settings; `null` when a side typed is not a number or nothing changes.
 */
export function resized(settings: Settings, width: number, height: number): SlideCommand | null {
  const [w, h] = [side(width), side(height)];
  if (w === null || h === null) return null;
  if (w === settings.size.width && h === settings.size.height) return null;
  return { type: "SetSettings", value: { ...settings, size: { width: w, height: h } } };
}

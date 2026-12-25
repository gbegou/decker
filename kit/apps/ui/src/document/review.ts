// Reviewing, as the window needs to know it: where a tracked change is, and which
// passage a comment asked for now would be about.
//
// The changes and the comments themselves are collected on the Rust side
// (decker-doc, review.rs).

import type { CommentId } from "../wire/CommentId";
import type { PlacedComment } from "../wire/PlacedComment";
import type { Scope } from "../wire/Scope";
import type { Selection } from "../wire/Selection";
import type { Span } from "../wire/Span";

/** What to select to show where a tracked change is; `null` for "all of them". */
export function selectionOf(scope: Scope): Selection | null {
  if (scope.type === "Block") return { type: "Block", value: scope.value };
  if (scope.type === "Span") {
    const { block, part, start, end } = scope.value;
    return { type: "Text", value: { anchor: { block, part, offset: start }, focus: { block, part, offset: end } } };
  }
  return null;
}

/**
 * The passage that is selected, when a comment can be about it: some text, all in one
 * paragraph (or one cell, one caption). `null` otherwise.
 */
export function passageOf(selection: Selection | null | undefined): Span | null {
  if (selection?.type !== "Text") return null;
  const { anchor, focus } = selection.value;
  // Two parts are the same when they are written the same.
  const together = anchor.block === focus.block && JSON.stringify(anchor.part) === JSON.stringify(focus.part);
  if (!together || anchor.offset === focus.offset) return null;
  return {
    block: focus.block,
    part: focus.part,
    start: Math.min(anchor.offset, focus.offset),
    end: Math.max(anchor.offset, focus.offset),
  };
}

/** The first comment on the passage the caret is in, which the panel then shows; `null` for none. */
export function commentAt(selection: Selection | null | undefined, comments: PlacedComment[]): CommentId | null {
  if (selection?.type !== "Text") return null;
  const { block, part, offset } = selection.value.focus;
  const here = ({ span }: PlacedComment) =>
    span !== null &&
    span.block === block &&
    JSON.stringify(span.part) === JSON.stringify(part) &&
    span.start <= offset &&
    offset <= span.end;
  return comments.find(here)?.comment.id ?? null;
}

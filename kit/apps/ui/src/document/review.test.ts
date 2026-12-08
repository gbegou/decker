import { expect, test } from "vitest";
import type { Position } from "../wire/Position";
import { passageOf, selectionOf } from "./review";

/** A place in the body of a block. */
const at = (block: number, offset: number): Position => ({ block, part: { type: "Body" }, offset });

test("a comment is about selected text of one paragraph, whichever way it was selected", () => {
  const backwards = { type: "Text" as const, value: { anchor: at(3, 9), focus: at(3, 4) } };
  expect(passageOf(backwards)).toEqual({ block: 3, part: { type: "Body" }, start: 4, end: 9 });
});

test("a caret alone, a selection over two paragraphs and a whole block take no comment", () => {
  expect(passageOf({ type: "Text", value: { anchor: at(3, 4), focus: at(3, 4) } })).toBeNull();
  expect(passageOf({ type: "Text", value: { anchor: at(3, 4), focus: at(5, 1) } })).toBeNull();
  expect(passageOf({ type: "Block", value: 3 })).toBeNull();
  expect(passageOf(null)).toBeNull();
});

test("the place of a change is what to select to show it", () => {
  const span = { block: 3, part: { type: "Body" as const }, start: 4, end: 9 };
  expect(selectionOf({ type: "Span", value: span })).toEqual({
    type: "Text",
    value: { anchor: at(3, 4), focus: at(3, 9) },
  });
  expect(selectionOf({ type: "Block", value: 7 })).toEqual({ type: "Block", value: 7 });
  expect(selectionOf({ type: "All" })).toBeNull();
});

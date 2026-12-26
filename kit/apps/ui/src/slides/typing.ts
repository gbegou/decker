// Typing on the canvas: the text of an element edited on the slide itself.
//
// As on the pages of a document, the window decides nothing about the text: a key is
// named (`typingInputOf`, which reuses the document's names of keys) and sent to the
// session as a `SlideInput`; the session moves the caret from where the letters are on
// the page and answers with what to draw (`SlideShown.text`). This file holds what the
// canvas needs to know besides: which elements have a text to type in, where the caret
// goes when typing starts, which key leaves the text.

import type { Pressed } from "../commands/shortcut";
import { inputOf } from "../document/keys";
import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { SlideInput } from "../wire/SlideInput";
import type { SlidePosition } from "../wire/SlidePosition";
import type { SlideSelection } from "../wire/SlideSelection";
import type { Text } from "../wire/Text";

/**
 * What a key pressed while a text is edited asks of the session, or `null` when it is
 * not an editing key (a letter, which arrives as typed text; a shortcut; Escape).
 */
export function typingInputOf(pressed: Pressed, mac: boolean): SlideInput | null {
  if (leavesText(pressed)) return null;
  const input = inputOf(pressed, mac);
  return input?.type === "Key" ? { type: "Key", value: input.value } : null;
}

/** Whether a key leaves the text: the box is then selected again. */
export function leavesText(pressed: Pressed): boolean {
  return pressed.key === "Escape";
}

/** Whether an element has a text that can be typed in on the canvas (a picture: its caption). */
export function typable(element: Element | null | undefined): boolean {
  const kind = element?.kind.type;
  // Words on a line would cross it: a line has them only when its file gave it some.
  if (element?.kind.type === "Shape" && ["Line", "Arrow"].includes(element.kind.value.kind)) return element.kind.value.body.paragraphs.length > 0;
  return kind === "Text" || kind === "Shape" || kind === "Table" || kind === "Picture";
}

/**
 * The element whose text Enter types in: the element itself, or, for a group, the
 * first element inside it (inside its groups too) that has a text: a shape drawn
 * without words has none. `null` when none has.
 */
export function enteredBy(element: Element | null | undefined): Element | null {
  if (!element) return null;
  if (element.kind.type !== "Group") return typable(element) ? element : null;
  for (const inside of element.kind.value.elements) {
    const found = enteredBy(inside);
    if (found && !(found.kind.type === "Shape" && found.kind.value.body.paragraphs.length === 0)) return found;
  }
  return null;
}

/** How many places a text has: one a character (not a unit of JavaScript), one an atom. */
export function placesOf(text: Text): number {
  let count = 0;
  for (const inline of text) count += inline.kind.type === "Run" ? Array.from(inline.kind.value.text).length : 1;
  return count;
}

/**
 * Where the caret goes when typing starts in an element without a click: at the end of
 * the last paragraph of a text box or a shape, at the end of the first cell of a table.
 * `null` for an element with no such text.
 */
export function startOfTyping(element: Element): SlidePosition | null {
  const id = element.id;
  if (element.kind.type === "Text" || element.kind.type === "Shape") {
    const paragraphs = element.kind.value.body.paragraphs;
    const last = Math.max(paragraphs.length - 1, 0);
    return { element: id, part: { type: "Paragraph", value: last }, offset: placesOf(paragraphs[last]?.text ?? []) };
  }
  if (element.kind.type === "Table") {
    const first = element.kind.value.table.rows[0]?.[0];
    if (first === undefined) return null;
    return { element: id, part: { type: "Cell", value: { row: 0, column: 0 } }, offset: placesOf(first) };
  }
  if (element.kind.type === "Picture") {
    return { element: id, part: { type: "Caption" }, offset: placesOf(element.kind.value.picture.caption) };
  }
  return null;
}

/** Where the caret goes in an element with no words yet. */
export function startOfBlank(element: ElementId): SlidePosition {
  return { element, part: { type: "Paragraph", value: 0 }, offset: 0 };
}

/** The selection with a bare caret at a place. */
export function typingIn(at: SlidePosition): SlideSelection {
  return { type: "Text", value: { from: at, to: at } };
}

/** A press of the mouse, and how many presses in a row it ends. */
export interface Press {
  /** When, in milliseconds. */
  time: number;
  /** Where on the screen, in pixels. */
  x: number;
  y: number;
  /** 1 for a click, 2 for the second press of a double click, 3 for a triple. */
  count: number;
}

/** How quick (in milliseconds) and how near (in pixels) a press must follow the one before to count with it. */
export const REPEAT_TIME = 500;
export const REPEAT_REACH = 4;

/**
 * A press, counted with the presses before it: a pointer event does not say whether it
 * is part of a double click (its `detail` is 0), so the canvas counts. A fourth press
 * starts again at one.
 */
export function nextPress(last: Press | null, time: number, x: number, y: number): Press {
  const near = last !== null && time - last.time <= REPEAT_TIME && Math.hypot(x - last.x, y - last.y) <= REPEAT_REACH;
  const count = near && last.count < 3 ? last.count + 1 : 1;
  return { time, x, y, count };
}

/**
 * The placeholder of a layout an element fills while it has no text yet (`title`, `body2`), else
 * `null`: the canvas says there what to do, and a single click types in it.
 */
export function emptyPlaceholder(element: Element | null | undefined): string | null {
  if (element?.kind.type !== "Text") return null;
  const { placeholder, body } = element.kind.value;
  return body.paragraphs.every((paragraph) => paragraph.text.length === 0) ? placeholder : null;
}

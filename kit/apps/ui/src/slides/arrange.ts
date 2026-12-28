// Small reckonings of the Arrange menu, kept out of the commands so that they are tested:
// a quarter turn, the elements of a kind, the list of the elements of a slide, and a
// size changed with its proportions kept.

import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { ElementKind } from "../wire/ElementKind";
import type { Rect } from "../wire/Rect";
import type { Text } from "../wire/Text";

/** An angle rotated by some degrees, brought back between -180 (excluded) and 180. */
export function rotatedBy(angle: number, by: number): number {
  const rotated = (((angle + by) % 360) + 360) % 360;
  return rotated > 180 ? rotated - 360 : rotated;
}

/** The elements of the slide, not inside a group, of a kind, in their order. */
export function sameKind(
  frames: readonly ElementFrame[],
  element: (id: ElementId) => Element | null,
  kind: ElementKind["type"],
): ElementId[] {
  return frames.filter((frame) => frame.group === null && element(frame.element)?.kind.type === kind).map((frame) => frame.element);
}

/** A rectangle with a new width or height, the other following so that its proportions stay. */
export function keptRatio(before: Rect, after: Rect): Rect {
  if (before.width <= 0 || before.height <= 0) return after;
  if (after.width !== before.width) return { ...after, height: (after.width * before.height) / before.width };
  if (after.height !== before.height) return { ...after, width: (after.height * before.width) / before.height };
  return after;
}

/** A name for an element in a list: its own name, else its kind and the start of its text, of `most` letters. */
export function labelOf(element: Element, most = 24): string {
  if (element.attrs.name !== "") return element.attrs.name;
  const kind = element.kind;
  const words =
    kind.type === "Text" || kind.type === "Shape"
      ? kind.value.body.paragraphs.map((paragraph) => lettersOf(paragraph.text)).join(" ")
      : kind.type === "Formula"
        ? kind.value.source
        : "";
  const start = words.trim().slice(0, most);
  return start === "" ? kind.type : `${kind.type} “${start}${words.trim().length > most ? "…" : ""}”`;
}

/** The letters of the runs of a text, whatever their style (formulas and notes left out). */
function lettersOf(text: Text): string {
  return text.map((inline) => (inline.kind.type === "Run" ? inline.kind.value.text : "")).join("");
}

// The kinds of text a block can be, as the person picks them in a list: "Paragraph",
// "Heading 1", "Numbered list"…
//
// On the Rust side this is `Shape` (decker-doc, edit/structure.rs). The list here says
// which ones the window offers and under which words.

import type { Shape } from "../wire/Shape";
import type { Words } from "../words/en";

/** One entry of the list. */
export interface ShapeChoice {
  /** A text that stands for the shape, as the value of an `<option>`. */
  key: string;
  shape: Shape;
  /** Its name, in the words table. */
  words: keyof Words;
}

/** The kinds of theorem decker has the printed word of ("Theorem", "Lemma"…). */
export const THEOREMS = [
  "theorem",
  "lemma",
  "proposition",
  "corollary",
  "definition",
  "remark",
  "example",
  "proof",
  "solution",
] as const;

/** The shapes offered, in the order of the list. */
export const SHAPES: ShapeChoice[] = [
  { key: "paragraph", shape: { type: "Paragraph" }, words: "shape.paragraph" },
  { key: "heading1", shape: { type: "Heading", value: 1 }, words: "shape.heading1" },
  { key: "heading2", shape: { type: "Heading", value: 2 }, words: "shape.heading2" },
  { key: "heading3", shape: { type: "Heading", value: 3 }, words: "shape.heading3" },
  { key: "bullets", shape: { type: "Item", value: { ordered: false } }, words: "shape.bullets" },
  { key: "numbers", shape: { type: "Item", value: { ordered: true } }, words: "shape.numbers" },
  { key: "quote", shape: { type: "Quote" }, words: "shape.quote" },
  ...THEOREMS.map((kind) => ({
    key: kind,
    shape: { type: "Theorem" as const, value: kind },
    words: `shape.${kind}` as const,
  })),
];

/** The parts of a letter, which the list offers in a document laid out as one. */
export const LETTER_SHAPES: ShapeChoice[] = (["sender", "recipient", "place-date", "signature", "enclosures"] as const).map(
  (part) => ({ key: part, shape: { type: "Styled", value: part }, words: `shape.${part}` }),
);

/**
 * The entry of the list for a shape; `null` for a shape the list does not offer (a
 * heading of level 5, a theorem of a kind of one's own, a named style), which the window then shows as it is.
 */
export function choiceOf(shape: Shape): ShapeChoice | null {
  // Two shapes are the same when they are written the same as JSON: they are small
  // values whose fields always come in the same order.
  const wanted = JSON.stringify(shape);
  return [...SHAPES, ...LETTER_SHAPES].find((choice) => JSON.stringify(choice.shape) === wanted) ?? null;
}

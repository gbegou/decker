// Texts of the document shown in an ordinary field (the title, the abstract).
//
// A text of the document is a list of elements: runs of characters with a style,
// formulas, citations (see wire/Inline.ts). An ordinary field can only hold plain
// characters, so a text is edited in one only when it is nothing but plain characters.

import type { CharStyle } from "../wire/CharStyle";
import type { Text } from "../wire/Text";

/** The style of characters with nothing special about them. */
export const PLAIN: CharStyle = {
  bold: false,
  italic: false,
  underline: false,
  strike: false,
  small_caps: false,
  code: false,
  script: "Normal",
  color: null,
  highlight: null,
  named: null,
  link: null,
  language: null,
};

/**
 * The characters of a text, when it is only plain characters; `null` when it holds
 * more (a formula, italics, a tracked change), which a field would lose.
 */
export function plainOf(text: Text): string | null {
  let characters = "";
  for (const inline of text) {
    const run = inline.kind.type === "Run" ? inline.kind.value : null;
    const plain = run !== null && JSON.stringify(run.style) === JSON.stringify(PLAIN);
    if (!run || !plain || inline.revision !== null || inline.comments.length > 0) return null;
    characters += run.text;
  }
  return characters;
}

/** A text of plain characters. */
export function textOf(characters: string): Text {
  if (characters === "") return [];
  return [{ kind: { type: "Run", value: { text: characters, style: PLAIN } }, revision: null, comments: [] }];
}

/** Whether a text pasted is entries in BibTeX (`@article{airy1841, …}`): an entry at its start, and its end. */
export function looksLikeBibliography(text: string): boolean {
  return /^\s*@[a-z]+\s*\{[^\s,{}]+,/i.test(text) && text.trimEnd().endsWith("}");
}

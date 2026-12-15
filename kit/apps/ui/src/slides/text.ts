// The notes of a slide in a plain field, and back.
//
// The notes are typed under the slide in an ordinary field (`parts/slides/Notes.svelte`).
// A field holds characters and line feeds only, so notes that hold more (a formula, a
// style) are not offered there. The texts of the elements are typed on the slide itself
// (see `typing.ts`).

import type { CharStyle } from "../wire/CharStyle";
import type { Text } from "../wire/Text";
import { textOf } from "../document/plain";

/** The style of characters with nothing special about them. */
const PLAIN: CharStyle = {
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
 * The notes of a slide as plain lines: its line breaks become line feeds. `null` when
 * they hold more than characters (a formula, a style), which a plain field would lose.
 */
export function notesPlain(text: Text): string | null {
  let plain = "";
  for (const inline of text) {
    if (inline.kind.type === "LineBreak") plain += "\n";
    else if (inline.kind.type === "Run" && JSON.stringify(inline.kind.value.style) === JSON.stringify(PLAIN)) {
      plain += inline.kind.value.text;
    } else return null;
  }
  return plain;
}

/** Notes typed in a plain field as a text: each line feed a line break. */
export function notesText(plain: string): Text {
  const text: Text = [];
  plain.split("\n").forEach((line, rank) => {
    if (rank > 0) text.push({ kind: { type: "LineBreak" }, revision: null, comments: [] });
    text.push(...textOf(line));
  });
  return text;
}

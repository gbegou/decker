// Editing the text of a text box in a plain field laid over it.
//
// The session does not yet say where each letter of a text box is on the page (there
// is no caret geometry for slides), so the canvas cannot draw a caret in the box. What
// it does instead: the paragraphs are put in an ordinary field over the box, one line
// a paragraph, and what the person changes there is sent to the session as editing
// commands (`Insert`, `Split`) on the stretch that changed. Styles of the words that
// were not touched stay as they are.
//
// A text is a row of *places*: one per character (a Unicode character, not a UTF-16
// unit of JavaScript) and one per atom (a formula, a citation, a line break). In the
// field an atom shows as one sign, ATOM, so that places and characters stay one to
// one and offsets can be counted on the field's text.

import type { CharStyle } from "../wire/CharStyle";
import type { Text } from "../wire/Text";
import type { TextBody } from "../wire/TextBody";
import { textOf } from "../document/plain";

/** What an atom (formula, citation, line break) shows as in the field. */
export const ATOM = "￼";

/** The characters of a text as the field shows them: one sign per place. */
export function plainLine(text: Text): string {
  return text.map((inline) => (inline.kind.type === "Run" ? inline.kind.value.text : ATOM)).join("");
}

/** The paragraphs of a body as the lines of the field; one empty line for an empty box. */
export function plainLines(body: TextBody): string[] {
  const lines = body.paragraphs.map((paragraph) => plainLine(paragraph.text));
  return lines.length > 0 ? lines : [""];
}

/** A place in the paragraphs: the paragraph and the offset in it. */
export interface Place {
  paragraph: number;
  offset: number;
}

/**
 * One edit that turns the old lines into the new: put `lines` in place of the stretch
 * from `from` to `to`. `lines` has one entry when no paragraph is made, more when the
 * person pressed Enter (each new entry starts a paragraph).
 */
export interface TextEdit {
  from: Place;
  to: Place;
  lines: string[];
}

/** The place of an index in the lines joined with a line feed between them. */
function placeOf(lines: readonly string[][], index: number): Place {
  let left = index;
  for (let paragraph = 0; paragraph < lines.length; paragraph++) {
    const length = lines[paragraph]!.length;
    if (left <= length) return { paragraph, offset: left };
    left -= length + 1;
  }
  const last = lines.length - 1;
  return { paragraph: last, offset: lines[last]!.length };
}

/**
 * The one edit that turns the old lines into the new ones: what lies between the part
 * both start with and the part both end with. `null` when they are the same.
 */
export function textEdit(before: readonly string[], after: readonly string[]): TextEdit | null {
  // `Array.from` splits a string into Unicode characters, so that offsets count
  // places as the session does.
  const old = Array.from(before.join("\n"));
  const now = Array.from(after.join("\n"));
  let start = 0;
  while (start < old.length && start < now.length && old[start] === now[start]) start++;
  let end = 0;
  while (end < old.length - start && end < now.length - start && old[old.length - 1 - end] === now[now.length - 1 - end]) {
    end++;
  }
  if (start === old.length && start === now.length) return null;
  const split = before.map((line) => Array.from(line));
  const middle = now.slice(start, now.length - end).join("");
  return { from: placeOf(split, start), to: placeOf(split, old.length - end), lines: middle.split("\n") };
}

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
};

/**
 * The style of the character before an offset of a text (of the first one at offset
 * 0): what letters typed there take, as in any word processor. Plain after an atom.
 */
export function styleAt(text: Text, offset: number): CharStyle {
  let left = Math.max(offset, 1);
  for (const inline of text) {
    const length = inline.kind.type === "Run" ? Array.from(inline.kind.value.text).length : 1;
    if (left <= length) return inline.kind.type === "Run" ? inline.kind.value.style : PLAIN;
    left -= length;
  }
  return PLAIN;
}

/** A text of characters in one style. */
export function styledText(characters: string, style: CharStyle): Text {
  if (characters === "") return [];
  return [{ kind: { type: "Run", value: { text: characters, style } }, revision: null, comments: [] }];
}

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

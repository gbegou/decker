// The speaker's notes as the presenter reads them.
//
// Notes are a text of the presentation (wire/Text.ts): runs of characters with a
// style, formulas, citations, line breaks between paragraphs. The presenter's window
// shows them as paragraphs of pieces: bold, italic, struck, underlined and code as
// such, a formula as its source, a citation as its keys. They are not typeset: the
// notes are read quickly, at any size, and a formula's source says enough there.

import type { Text } from "../wire/Text";

/** A piece of a paragraph of notes, with how it is drawn. */
export interface NotePiece {
  text: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  /** Code, or the source of a formula: in a font of fixed width. */
  code: boolean;
}

/** A piece of plain words. */
function plain(text: string): NotePiece {
  return { text, bold: false, italic: false, underline: false, strike: false, code: false };
}

/** The words of a text with nothing but its characters: for a footnote inside notes. */
function wordsOf(text: Text): string {
  return noteParagraphs(text)
    .map((paragraph) => paragraph.map((piece) => piece.text).join(""))
    .join(" ");
}

/** The paragraphs of notes, each a list of pieces; no paragraph when there are no notes. */
export function noteParagraphs(text: Text): NotePiece[][] {
  if (text.length === 0) return [];
  const paragraphs: NotePiece[][] = [[]];
  for (const { kind } of text) {
    const paragraph = paragraphs[paragraphs.length - 1] ?? [];
    switch (kind.type) {
      case "LineBreak":
        paragraphs.push([]);
        break;
      case "Run": {
        const { bold, italic, underline, strike, code } = kind.value.style;
        paragraph.push({ text: kind.value.text, bold, italic, underline, strike, code });
        break;
      }
      case "Math":
        paragraph.push({ ...plain(kind.value.source), code: true });
        break;
      case "Citation":
        paragraph.push(plain(`[${kind.value.items.map((item) => `@${item.key}`).join("; ")}]`));
        break;
      case "Reference":
        paragraph.push(plain(`@${kind.value.label}`));
        break;
      case "Acronym":
        paragraph.push(plain(kind.value.key));
        break;
      case "Note":
        paragraph.push(plain(` (${wordsOf(kind.value.content)})`));
        break;
      default:
        // An entry of the index prints nothing.
        break;
    }
  }
  return paragraphs;
}

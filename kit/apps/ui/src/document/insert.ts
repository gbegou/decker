// What the Insert menu of decker Write puts in a document besides text: the lists the
// document builds from itself, a page break, a block of raw Typst, an index mark.

import type { AnswerForm } from "../wire/AnswerForm";
import type { BlockKind } from "../wire/BlockKind";
import type { OpenDocument } from "./open.svelte";
import type { Listing } from "../wire/Listing";
import type { Text } from "../wire/Text";
import type { CommandId } from "../commands/registry";

/** The lists the Insert menu offers, with the id of the command that inserts each. */
export const LISTINGS: { id: CommandId; listing: Listing }[] = [
  { id: "insertContents", listing: "Contents" },
  { id: "insertFigureList", listing: "Figures" },
  { id: "insertTableList", listing: "Tables" },
  { id: "insertIndex", listing: "Index" },
  { id: "insertSymbolList", listing: "Symbols" },
  { id: "insertAcronymList", listing: "Acronyms" },
  { id: "insertCreditList", listing: "Credits" },
];

/** The block of a list the document builds from itself. */
export function listingBlock(listing: Listing): BlockKind {
  return { type: "Listing", value: listing };
}

/** The sizes of a new space for an answer: lines, or centimeters. */
export const usualSize = (form: AnswerForm): number => (form === "Lines" ? 6 : form === "None" ? 0 : 5);

/** A new space for an answer: six ruled lines. */
export const ANSWER: BlockKind = { type: "Answer", value: { form: "Lines", size: usualSize("Lines"), points: null } };

/** A new block of raw Typst: empty, to be written in its panel. */
export const RAW: BlockKind = { type: "Raw", value: { typst: "", latex: "", from_here: false } };

/**
 * The characters of a stretch of a text, from one offset to another: the words an
 * index entry is made of. An atom (a formula) counts as one place and gives nothing.
 */
export function wordsOf(text: Text, start: number, end: number): string {
  let place = 0;
  let words = "";
  for (const inline of text) {
    if (inline.kind.type !== "Run") {
      place += 1;
      continue;
    }
    // Offsets count characters, not the UTF-16 units of JavaScript strings.
    for (const character of Array.from(inline.kind.value.text)) {
      if (place >= start && place < end) words += character;
      place += 1;
    }
  }
  return words.replace(/\s+/g, " ").trim();
}

/** An index entry as a field shows it: its levels joined by `!`, as in the source. */
export function entryText(entry: string[]): string {
  return entry.join("!");
}

/** An index entry from what was typed in its field: `tide!spring` is two levels. */
export function entryOf(typed: string): string[] {
  return typed
    .split("!")
    .map((level) => level.trim())
    .filter((level) => level !== "");
}

/** The text of the body of a block, for the kinds whose body is one text. */
export function bodyOf(kind: BlockKind): Text | null {
  switch (kind.type) {
    case "Paragraph":
    case "Heading":
    case "ListItem":
    case "Theorem":
    case "Quote":
    case "Styled":
      return kind.value.text;
    default:
      return null;
  }
}

/**
 * The words selected in the body of one block, as an index entry takes them; empty
 * when nothing is selected there.
 */
export async function selectedWords(document: OpenDocument): Promise<string> {
  const selection = document.shown?.selection;
  if (selection?.type !== "Text") return "";
  const { anchor, focus } = selection.value;
  if (anchor.block !== focus.block || anchor.part.type !== "Body" || focus.part.type !== "Body") return "";
  const block = await document.block(anchor.block);
  const text = block ? bodyOf(block.kind) : null;
  if (!text) return "";
  return wordsOf(text, Math.min(anchor.offset, focus.offset), Math.max(anchor.offset, focus.offset));
}

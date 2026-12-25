// Misspelled words as the window keeps them: the list the session reports with its deltas,
// and what is drawn from it.
//
// The session says which words are misspelled (ranges of a text); the host says where they
// are on the pages (boxes). This file holds the plain logic between the two, with no
// window in it, so that it can be tested: keeping the list up to date, hiding the word
// the caret is in, and finding which pages are on screen.

import type { BlockId } from "../wire/BlockId";
import type { Misspellings } from "../wire/Misspellings";
import type { Misspelt } from "../wire/Misspelt";
import type { Position } from "../wire/Position";
import type { Selection } from "../wire/Selection";
import type { Spot } from "../wire/Spot";
import type { Squiggle } from "../wire/Squiggle";

/** The misspelled words of the blocks that have some, by block. */
export type MisspeltWords = ReadonlyMap<BlockId, Misspelt[]>;

/**
 * The list after a delta said `reported` (`null` when the delta said nothing about
 * spelling). A whole report replaces the list; otherwise each block it names replaces
 * that block's words, and a block with no words is removed. The old list is not changed.
 */
export function applyMisspellings(current: MisspeltWords, reported: Misspellings | null): MisspeltWords {
  if (reported === null) return current;
  const next = new Map(reported.whole ? [] : current);
  for (const { block, words } of reported.blocks) {
    if (words.length === 0) next.delete(block);
    else next.set(block, words);
  }
  return next;
}

/** How many misspelled words the list holds. */
export function countWords(words: MisspeltWords): number {
  let count = 0;
  for (const list of words.values()) count += list.length;
  return count;
}

/**
 * The squiggles that remain when a delta has reported: those of a block now clean are
 * dropped at once, so that a corrected word loses its line without waiting for the boxes
 * to be asked again. A whole report with no word drops every one.
 */
export function afterReport(squiggles: Squiggle[], reported: Misspellings | null, words: MisspeltWords): Squiggle[] {
  if (reported === null) return squiggles;
  if (words.size === 0) return [];
  const clean = new Set(reported.blocks.filter((block) => block.words.length === 0).map((block) => block.block));
  if (clean.size === 0) return squiggles;
  return squiggles.filter((squiggle) => !clean.has(squiggle.block));
}

/** Whether two parts of a block (a body, a cell…) are the same. */
const samePart = (a: unknown, b: unknown): boolean => JSON.stringify(a) === JSON.stringify(b);

/**
 * The place of the caret when the selection is a bare caret in a text; `null` for a
 * selection of several characters, of a block, or none.
 */
export function caretOf(selection: Selection | undefined): Position | null {
  if (selection?.type !== "Text") return null;
  const { anchor, focus } = selection.value;
  const same = anchor.block === focus.block && anchor.offset === focus.offset && samePart(anchor.part, focus.part);
  return same ? focus : null;
}

/** Whether the caret is in the word, or touching its first or last letter. */
export function holdsCaret(word: { block: BlockId; part: unknown; start: number; end: number }, caret: Position | null): boolean {
  if (!caret || caret.block !== word.block || !samePart(caret.part, word.part)) return false;
  return word.start <= caret.offset && caret.offset <= word.end;
}

/** One line of a wavy underline to draw: a box on a page, in points, and the word it is under. */
export interface Underline extends Spot {
  /** The word, as `block:start`, to key the drawing by and to name it in tests. */
  key: string;
}

/**
 * The lines to draw under misspelled words, one for each line a word runs over. The word the
 * caret is in is left out: it is being typed, and a line under half a word is noise.
 */
export function underlines(squiggles: Squiggle[], caret: Position | null): Underline[] {
  const lines: Underline[] = [];
  for (const squiggle of squiggles) {
    if (holdsCaret(squiggle, caret)) continue;
    squiggle.boxes.forEach((box, rank) => {
      lines.push({ ...box, key: `${squiggle.block}:${JSON.stringify(squiggle.part)}:${squiggle.start}:${rank}` });
    });
  }
  return lines;
}

/** Where a page lies in the scrolling area, from its top. */
export interface Sheet {
  top: number;
  height: number;
}

/**
 * The first and the last page that show in a window of `height` pixels scrolled by
 * `scrolled`, with `margin` pixels on each side so that the next page is ready before it
 * is scrolled to. `null` when there is no page.
 */
export function visiblePages(sheets: Sheet[], scrolled: number, height: number, margin: number): [number, number] | null {
  const top = scrolled - margin;
  const bottom = scrolled + height + margin;
  let first = -1;
  let last = -1;
  sheets.forEach((sheet, rank) => {
    if (sheet.top + sheet.height < top || sheet.top > bottom) return;
    if (first < 0) first = rank;
    last = rank;
  });
  return first < 0 ? null : [first, last];
}

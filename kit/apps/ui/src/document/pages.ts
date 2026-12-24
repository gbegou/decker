// The pages of an open document, as the window holds them.
//
// The session does not send every page after every key: a *delta* carries only the
// pages that changed, and how many pages there are now. Of the pages nobody looks at it
// says the size alone; their picture comes when they are looked at. These functions keep
// the window's list in step. How a page is drawn is in `sheet.ts`.

import type { BlankPage } from "../wire/BlankPage";
import type { Delta } from "../wire/Delta";
import type { EchoDelta } from "../wire/EchoDelta";
import type { PageView } from "../wire/PageView";
import { say } from "../words/words";

/** A page as the window holds it: with its picture, or without while nobody looked at it. */
export type HeldPage = Omit<PageView, "svg"> & {
  /** Its picture, as SVG; `null` until it comes. */
  svg: string | null;
};

/**
 * The list of pages after a delta (or an echo): the changed pages replace the old ones at
 * their place, and the list is cut or grown to the new count. A place whose page has not
 * arrived yet holds `undefined`.
 */
export function mergePages(
  pages: readonly (HeldPage | undefined)[],
  delta: Pick<Delta | EchoDelta, "page_count" | "pages" | "blank">,
): (HeldPage | undefined)[] {
  const merged = pages.slice(0, delta.page_count);
  while (merged.length < delta.page_count) merged.push(undefined);
  const put = (page: BlankPage | PageView, svg: string | null) => {
    if (page.index < delta.page_count) merged[page.index] = { ...page, svg };
  };
  // Until the new picture of a page out of sight comes, the one it had stands for it.
  for (const page of delta.blank) put(page, merged[page.index]?.svg ?? null);
  for (const page of delta.pages) put(page, page.svg);
  return merged;
}

/**
 * Which page is read, of how many, with the number printed on it when that is another one (the
 * front matter of a book is numbered i, ii, iii).
 */
function pageRead(pages: number, reading: { rank: number; label: string | null }): string {
  if (pages < 2) return say("status.pages", { count: pages });
  const at = Math.min(reading.rank + 1, pages);
  if (reading.label && reading.label !== String(at)) return say("status.pageLabel", { label: reading.label, at, count: pages });
  return say("status.pageOf", { at, count: pages });
}

/**
 * What the status bar counts of a document: its pages and its words, with the words
 * that say how many. The words of the selected text and of the section of the caret
 * follow when there are some. While a long document is being laid out (`laying`), how many
 * pages it has is not known: these words are said in the place of the number. A document that
 * was just opened has no count yet (`words` is `null`): nothing says that it is empty.
 */
export function documentCounts(
  pages: number,
  words: number | null,
  selected: number | null = null,
  section: number | null = null,
  laying = false,
  reading: { rank: number; label: string | null } = { rank: 0, label: null },
): { name: string; text: string }[] {
  if (words === null) return [{ name: "pages", text: say("status.laying") }];
  const counts = [
    { name: "pages", text: laying ? say("status.laying") : pageRead(pages, reading) },
    { name: "words", text: say("status.words", { count: words }) },
  ];
  if (selected !== null) counts.push({ name: "selected", text: say("status.selected", { count: selected }) });
  // A section as long as the document says nothing more than the document does.
  if (section !== null && section !== words) counts.push({ name: "section", text: say("status.section", { count: section }) });
  return counts;
}

/** How many CSS pixels a typographic point takes on screen at zoom 1 (96 / 72). */
export const PIXELS_PER_POINT = 96 / 72;

/** What is left beside a page when it is made to fit, in pixels: its margins on the desk and the scroll bar. */
const BESIDE = 42;

/** The smallest a page is made by itself: under half its size a text cannot be read, and scrolling is better. */
const SMALLEST = 0.5;

/** The zoom at which a page `width` points wide shows whole in an area `area` pixels wide: 1 when there is room for it. */
export function zoomThatFits(area: number, width: number): number {
  if (area <= 0 || width <= 0) return 1;
  return Math.min(1, Math.max(SMALLEST, (area - BESIDE) / (width * PIXELS_PER_POINT)));
}

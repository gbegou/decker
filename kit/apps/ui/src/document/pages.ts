// The pages of an open document, as the window holds them.
//
// The session does not send every page after every key: a *delta* carries only the
// pages that changed, and how many pages there are now. These functions keep the
// window's list in step.

import type { Delta } from "../wire/Delta";
import type { PageView } from "../wire/PageView";
import { say } from "../words/words";

/**
 * The list of pages after a delta: the changed pages replace the old ones at their
 * place, and the list is cut or grown to the new count. A place whose page has not
 * arrived yet holds `undefined`.
 */
export function mergePages(pages: readonly (PageView | undefined)[], delta: Delta): (PageView | undefined)[] {
  const merged = pages.slice(0, delta.page_count);
  while (merged.length < delta.page_count) merged.push(undefined);
  for (const page of delta.pages) {
    if (page.index < delta.page_count) merged[page.index] = page;
  }
  return merged;
}

/**
 * What the status bar counts of a document: its pages and its words, with the words
 * that say how many. The words of the selected text and of the section of the caret
 * follow when there are some.
 */
export function documentCounts(
  pages: number,
  words: number,
  selected: number | null = null,
  section: number | null = null,
): { name: string; text: string }[] {
  const counts = [
    { name: "pages", text: pages === 1 ? say("status.page") : say("status.pages", { count: pages }) },
    { name: "words", text: words === 1 ? say("status.word") : say("status.words", { count: words }) },
  ];
  if (selected !== null) counts.push({ name: "selected", text: say("status.selected", { count: selected }) });
  // A section as long as the document says nothing more than the document does.
  if (section !== null && section !== words) counts.push({ name: "section", text: say("status.section", { count: section }) });
  return counts;
}

/** How many CSS pixels a typographic point takes on screen at zoom 1 (96 / 72). */
export const PIXELS_PER_POINT = 96 / 72;

/**
 * The picture of each page as an address an `<img>` can show.
 *
 * A page arrives as the text of an SVG picture. Showing it through `<img>` keeps it
 * apart from the rest of the window (its styles and names cannot clash with ours).
 * The browser needs an address for that: `URL.createObjectURL` gives one for a piece
 * of memory, which must be given back (`revokeObjectURL`) when the page changes.
 */
export class PageImages {
  /** For each page, the SVG the address was made from, and the address. */
  private made = new Map<number, { svg: string; address: string }>();

  /** The address of the picture of a page. */
  of(page: PageView): string {
    const known = this.made.get(page.index);
    if (known?.svg === page.svg) return known.address;
    if (known) URL.revokeObjectURL(known.address);
    const address = URL.createObjectURL(new Blob([page.svg], { type: "image/svg+xml" }));
    this.made.set(page.index, { svg: page.svg, address });
    return address;
  }

  /** Gives back every address: the document is closed. */
  clear(): void {
    for (const { address } of this.made.values()) URL.revokeObjectURL(address);
    this.made.clear();
  }
}

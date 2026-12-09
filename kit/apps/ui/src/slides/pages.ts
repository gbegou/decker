// The pages of a presentation, as the window holds them: by slide, not by rank.
//
// A `SlideDelta` sends only the pages that changed, and the order of the slides. A
// slide moved in the sorter keeps its page; a slide that is gone loses it.

import type { PageView } from "../wire/PageView";
import type { SlideDelta } from "../wire/SlideDelta";
import type { SlideId } from "../wire/SlideId";

/** The pages after a delta: those that changed replace the old, those of slides gone go. */
export function mergeSlidePages(pages: ReadonlyMap<SlideId, PageView>, delta: SlideDelta): Map<SlideId, PageView> {
  const merged = new Map<SlideId, PageView>();
  for (const slide of delta.slides) {
    const kept = pages.get(slide);
    if (kept) merged.set(slide, kept);
  }
  for (const { slide, page } of delta.pages) {
    if (delta.slides.includes(slide)) merged.set(slide, page);
  }
  return merged;
}

/**
 * The picture of each slide as an address an `<img>` can show, made from the text of
 * its SVG (see `PageImages` of documents, which this mirrors with slides for keys). An
 * address is given back when its slide gets another picture, and all of them by
 * `clear`.
 */
export class SlideImages {
  /** For each slide (or layout, by a name), the SVG the address was made from, and the address. */
  private made = new Map<SlideId | string, { svg: string; address: string }>();

  /** The address of the picture of a slide's page (or of a layout's, by a name). */
  of(slide: SlideId | string, page: PageView): string {
    const known = this.made.get(slide);
    if (known?.svg === page.svg) return known.address;
    if (known) URL.revokeObjectURL(known.address);
    const address = URL.createObjectURL(new Blob([page.svg], { type: "image/svg+xml" }));
    this.made.set(slide, { svg: page.svg, address });
    return address;
  }

  /** Gives back every address: the window that showed them is gone. */
  clear(): void {
    for (const { address } of this.made.values()) URL.revokeObjectURL(address);
    this.made.clear();
  }
}

// The pictures of the slide list of decker Stage.
//
// The window has the page of every slide, whole, for the canvas. A slide without a photo or a
// plot is shown in the list with that page: text and drawings are fine at any size. For one that
// has some, the list asks the host for the same page with its pictures small (width.ts says why),
// and shows the page it has until that one comes.

import type { PageView } from "../wire/PageView";
import type { SlideId } from "../wire/SlideId";

/** A small page kept: the whole page it was asked for, and its width. */
interface Small {
  /** The page it was asked for; another (the slide changed) asks again. */
  of: PageView;
  width: number;
  /** The small page; the one before while it has not come, `null` before the first. */
  page: PageView | null;
}

export class Thumbnails {
  /** The small pages, by slide, as they come. */
  private small = $state.raw<ReadonlyMap<SlideId, Small>>(new Map());
  /** The slides one is asked for: one at a time each, or every key typed would ask one. */
  private asking = new Set<SlideId>();

  constructor(
    /** Asks the host. */
    private readonly ask: (slide: SlideId, width: number) => Promise<PageView | null>,
  ) {}

  /** The page to show for a slide in a thumbnail of some width, from the page of the canvas. */
  of(slide: SlideId, page: PageView, width: number): PageView {
    if (!page.svg.includes("<image")) return page;
    const known = this.small.get(slide);
    if (known?.of !== page || known.width !== width) void this.fetch(slide, page, width);
    return known?.page ?? page;
  }

  /** Asks the small page of a slide, unless one is on its way: its coming draws the list again, which then asks. */
  private async fetch(slide: SlideId, of: PageView, width: number): Promise<void> {
    if (this.asking.has(slide)) return;
    this.asking.add(slide);
    // One the host cannot give is as one there is not: the page of the canvas stays.
    const page = await this.ask(slide, width).catch(() => null);
    this.asking.delete(slide);
    this.small = new Map(this.small).set(slide, { of, width, page });
  }
}

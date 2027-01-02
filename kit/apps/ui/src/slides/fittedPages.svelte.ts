// The pages of a presentation with their pictures as large as a view of decker Stage shows them:
// the slide list, and the canvas.
//
// The window has the page of every slide, whole. A slide without a photo or a plot is shown with
// that page: text and drawings are fine at any size. For one that has some, the view asks the host
// for the same page with its pictures brought down to its size (width.ts says why), and shows the
// page it has until that one comes.

import type { PageView } from "../wire/PageView";
import type { SlideId } from "../wire/SlideId";

/** A page kept: the whole page it was asked for, and its width. */
interface Fitted {
  /** The page it was asked for; another (the slide changed) asks again. */
  of: PageView;
  width: number;
  /** The page with its pictures brought down; the one before while it has not come, `null` before the first. */
  page: PageView | null;
}

/** `Key`: what tells the pages apart, usually the slide. */
export class FittedPages<Key = SlideId> {
  /** Those pages, by slide, as they come. */
  private fitted = $state.raw<ReadonlyMap<Key, Fitted>>(new Map());
  /** The slides one is asked for: one at a time each, or every key typed would ask one. */
  private asking = new Set<Key>();

  constructor(
    /** Asks the host. */
    private readonly ask: (slide: Key, width: number) => Promise<PageView | null>,
  ) {}

  /** The page to show for a slide in a view of some width, from its whole page. */
  of(slide: Key, page: PageView, width: number): PageView {
    if (!page.svg.includes("<image")) return page;
    const known = this.fitted.get(slide);
    if (known?.of !== page || known.width !== width) void this.fetch(slide, page, width);
    return known?.page ?? page;
  }

  /** Asks the page of a slide for a view, unless one is on its way: its coming draws the list again, which then asks. */
  private async fetch(slide: Key, of: PageView, width: number): Promise<void> {
    if (this.asking.has(slide)) return;
    this.asking.add(slide);
    // One the host cannot give is as one there is not: the whole page stays.
    const page = await this.ask(slide, width).catch(() => null);
    this.asking.delete(slide);
    this.fitted = new Map(this.fitted).set(slide, { of, width, page });
  }
}

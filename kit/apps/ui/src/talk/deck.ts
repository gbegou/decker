// What decker Talk presents: a "deck", whichever it comes from.
//
// A talk is given from a decker presentation (opened by Talk, or followed while decker Stage
// edits it) or from a PDF made elsewhere (a Beamer talk, a PowerPoint export). The
// presenter's view, the audience's window, the strip and the overview only need what this
// interface gives: the moments in order, the picture of each, the notes, the links. Each
// source gives them its own way (`presentationDeck.svelte.ts`, `pdfDeck.svelte.ts`).
//
// A moment is a slide at a click (`Moment` of `slides/present.ts`). A page of a PDF stands
// where a slide would: its moment is `{ slide: rank of the page, click: 0 }`, so the logic of
// moving on, numbers and jumps is the same for both. Only `showing` and `place` tell the host
// which it is.

import type { Moment } from "../slides/present";
import type { LinkTarget } from "../wire/LinkTarget";
import type { PageView } from "../wire/PageView";
import type { InkPlace } from "../wire/InkPlace";
import type { SessionId } from "../wire/SessionId";
import type { Showing } from "../wire/Showing";
import type { Size } from "../wire/Size";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { SlideLayers } from "../wire/SlideLayers";
import type { Text } from "../wire/Text";

/** The notes of a moment, as the presenter reads them. */
export type DeckNotes =
  /** The notes of a decker slide: a text with styles. */
  | { kind: "text"; text: Text }
  /** The note of a page of a PDF, from the file beside it: Markdown, which can be edited. */
  | { kind: "markdown"; text: string; editable: boolean }
  /** The right half of a page of a Beamer talk with notes on a second screen: a picture. */
  | { kind: "page"; page: number }
  /** No notes. */
  | { kind: "none" };

/** A place on a slide that leads somewhere when the presenter clicks it. */
export interface DeckLink {
  /** Its box, as fractions of the slide's width and height from the top left corner. */
  x: number;
  y: number;
  width: number;
  height: number;
  /** Where it leads: another page, or an address outside. */
  target: LinkTarget;
}

/** What can be presented. */
export interface Deck {
  /** A presentation of decker, or a PDF. */
  readonly kind: "presentation" | "pdf";
  /** The session it is open under (the presenter's, or decker Stage's when Talk follows it). */
  readonly session: SessionId;
  /** Its name, for the title of the window. */
  readonly name: string;
  /** The folder of its files (where the videos of a presentation are). */
  readonly folder: string;
  /** Whether it has come: the moments are known. */
  readonly ready: boolean;
  /** The size of its slides, in points. */
  readonly size: Size;
  /** Every moment of the talk, in order. */
  readonly moments: Moment[];
  /**
   * The picture of a slide at a click (or of a page), for a view `width` pixels wide (see
   * slides/width.ts); `null` when there is none such. What the talk comes to next is then asked
   * too, for the same view: it is there when it is wanted.
   */
  present(slide: SlideId, click: number, width: number): Promise<PageView | null>;
  /** The layers of a slide with builds, to play them; `null` for a slide without, or a page of a PDF. */
  layers(slide: SlideId, width: number): Promise<SlideLayers | null>;
  /** The decker slide of a moment, for how it comes in and its videos; `null` for a page of a PDF. */
  slide(id: SlideId | null): Slide | null;
  /**
   * The picture of a slide for the strip and the overview, where it is `width` pixels wide, once
   * it has come (asked when first wanted).
   */
  thumbnail(id: SlideId, width: number): PageView | undefined;
  /** The notes of a slide. */
  notes(id: SlideId | null): DeckNotes;
  /** The links of a slide (only a PDF has them). */
  links(id: SlideId | null): DeckLink[];
  /** What the host is told is shown, for a moment. */
  showing(moment: Moment): Showing;
  /** Where ink drawn at a moment belongs. */
  place(moment: Moment): InkPlace;
  /** The talk is over: a deck the window opened is closed, one it follows is left. */
  close(): Promise<void>;
}

/** The moments of a PDF of `count` pages: each page, once. */
export function pageMoments(count: number): Moment[] {
  return Array.from({ length: count }, (_, page) => ({ slide: page, click: 0 }));
}

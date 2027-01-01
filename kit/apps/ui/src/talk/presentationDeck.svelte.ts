// A decker presentation presented by decker Talk: opened by Talk itself (`OpenPresentation`),
// or followed while another window keeps it open (`FollowedPresentation`): the audience's
// window, and Talk presenting what decker Stage edits, unsaved changes included.
//
// The moments are those of Stage's present mode (`momentsOf` in slides/present.ts): every click
// of every slide of the talk, or of the edition presented. The pictures come from the session (`SlidesPresent`), or its
// layers when it has builds (`SlidesLayers`).

import { nameOf } from "../settings/settings";
import { findSlide } from "../slides/model";
import { editionsOf, slidesIn } from "../slides/editions";
import { clicksOf, momentsOf, type Moment } from "../slides/present";
import type { Edition } from "../wire/Edition";
import type { InkPlace } from "../wire/InkPlace";
import type { PageView } from "../wire/PageView";
import type { SlidesModel } from "../wire/SlidesModel";
import type { SessionId } from "../wire/SessionId";
import type { Showing } from "../wire/Showing";
import type { Size } from "../wire/Size";
import type { Slide } from "../wire/Slide";
import type { SlideId } from "../wire/SlideId";
import type { SlideLayers } from "../wire/SlideLayers";
import type { Deck, DeckLink, DeckNotes } from "./deck";

/** What a deck needs of an open or followed presentation. */
export interface PresentationSource {
  readonly session: SessionId;
  /** The presentation, whole, once it has come. */
  readonly model: SlidesModel | null;
  /** The edition presented; `null` for the talk. */
  readonly presented: string | null;
  /** Presents an edition in every window. */
  presentEdition(edition: string | null): Promise<void>;
  /** The page of a slide at a click, for a view `width` pixels wide, or whole. */
  present(slide: SlideId, click: number, width?: number): Promise<PageView | null>;
  /** The layers of a slide with builds, for a view `width` pixels wide, or whole. */
  layers(slide: SlideId, width?: number): Promise<SlideLayers | null>;
}

/** The size of a slide when the presentation has not come yet. */
const USUAL: Size = { width: 960, height: 540 };

export class PresentationDeck implements Deck {
  readonly kind = "presentation";
  /** The pictures of the slides as they first appear, for the strip, as they come: by slide and width. */
  private thumbnails = $state.raw<Map<string, PageView>>(new Map());
  /** The pictures asked for the strip, by slide and width. */
  private asked = new Set<string>();
  /** The model the pictures of the strip are of: another (an edit in Stage) asks them again. */
  private pictured: SlidesModel | null = null;
  /**
   * The layers asked for, by the slide as it was then (an edit makes another slide, asked again)
   * and by the width of the view (`undefined`: whole).
   */
  private layered = new WeakMap<Slide, Map<number | undefined, Promise<SlideLayers | null>>>();
  /** Every moment of the talk, following the model. */
  readonly moments: Moment[];

  constructor(
    /** The presentation. */
    readonly source: PresentationSource,
    /** Where it is: its folder, or the file it was opened from. */
    private readonly path: string,
    /** The folder of its files, where its videos are. */
    readonly folder: string,
    /** What to do at the end: close the session, or only stop following it. */
    private readonly ending: () => Promise<void>,
  ) {
    // A `$derived` made in the constructor, where the source is known.
    this.moments = $derived(source.model ? momentsOf(source.model, source.presented) : []);
  }

  get session(): SessionId {
    return this.source.session;
  }

  get name(): string {
    return nameOf(this.path);
  }

  get ready(): boolean {
    return this.source.model !== null;
  }

  get size(): Size {
    return this.source.model?.settings.size ?? USUAL;
  }

  /** The editions it can be presented in, the talk first. */
  get editions(): Edition[] {
    return editionsOf(this.source.model);
  }

  /** Whether an edition has no slide. */
  isEmpty(edition: Edition): boolean {
    return this.source.model === null || slidesIn(this.source.model, edition.id).length === 0;
  }

  /**
   * The page of a moment. One the session refuses is as one there is not: the page before stays,
   * and the refusal is in the log already (diagnosis/calls.ts).
   */
  present(slide: SlideId, click: number, width?: number): Promise<PageView | null> {
    this.prepare(slide);
    return this.source.present(slide, click, width).catch(() => null);
  }

  layers(id: SlideId, width?: number): Promise<SlideLayers | null> {
    const slide = this.slide(id);
    if (!slide) return Promise.resolve(null);
    const asked = this.layersOf(slide, width);
    this.prepare(id);
    return asked;
  }

  /** The layers of a slide as it is now, asked once for each width. */
  private layersOf(slide: Slide, width?: number): Promise<SlideLayers | null> {
    const known = this.layered.get(slide) ?? new Map<number | undefined, Promise<SlideLayers | null>>();
    this.layered.set(slide, known);
    const asked = known.get(width) ?? this.source.layers(slide.id, width);
    known.set(width, asked);
    return asked;
  }

  /**
   * Asks for the layers of the next slide with builds after a slide, so that they are there
   * when the talk comes to it: the first ones take the time of a typesetting.
   */
  private prepare(after: SlideId): void {
    const { model, presented } = this.source;
    const slides = model ? slidesIn(model, presented) : [];
    const following = slides.slice(slides.indexOf(after) + 1).map((id) => findSlide(model, id));
    const next = following.find((slide) => slide !== null && clicksOf(slide) > 0);
    if (next) void this.layersOf(next);
  }

  slide(id: SlideId | null): Slide | null {
    return findSlide(this.source.model, id);
  }

  thumbnail(id: SlideId, width: number): PageView | undefined {
    if (this.source.model !== this.pictured) {
      // The presentation changed: its pictures are asked again. The pictures kept are let go
      // once this drawing is over (a state is not changed while it is read for a drawing).
      this.pictured = this.source.model;
      this.asked.clear();
      queueMicrotask(() => (this.thumbnails = new Map()));
    }
    const key = `${id}:${width}`;
    if (!this.asked.has(key)) {
      this.asked.add(key);
      void this.present(id, 0, width).then((page) => {
        if (page) this.thumbnails = new Map(this.thumbnails).set(key, page);
      });
    }
    return this.thumbnails.get(key);
  }

  notes(id: SlideId | null): DeckNotes {
    const slide = this.slide(id);
    return slide ? { kind: "text", text: slide.notes } : { kind: "none" };
  }

  links(): DeckLink[] {
    return [];
  }

  showing(moment: Moment): Showing {
    return { type: "Slide", value: { slide: moment.slide, click: moment.click } };
  }

  place(moment: Moment): InkPlace {
    return { type: "Slide", value: moment.slide };
  }

  close(): Promise<void> {
    return this.ending();
  }
}

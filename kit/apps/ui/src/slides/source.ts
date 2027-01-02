// What the canvas needs of a presentation: the slide to show, the frames of its
// elements, what is selected, the caret in a text, and a way to send selections,
// commands and the keys of a text.
//
// The canvas knows nothing more of where these come from (nor whether it shows a slide
// or a layout being edited). decker Stage gives it its
// `OpenPresentation`; a drawing inside a document (a one-slide presentation with a
// session of its own) gives it the same, opened by `OpenPresentation.openDrawing`.

import type { InOrder } from "../document/order";
import type { Container } from "../wire/Container";
import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { Citable } from "../wire/Citable";
import type { Offer } from "../wire/Offer";
import type { PageView } from "../wire/PageView";
import type { Size } from "../wire/Size";
import type { Slide } from "../wire/Slide";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideId } from "../wire/SlideId";
import type { SlideInput } from "../wire/SlideInput";
import type { SlideSelection } from "../wire/SlideSelection";
import type { TextShown } from "../wire/TextShown";
import type { HeldLayers } from "./layers";
import type { SlideFinds } from "./found.svelte";
import type { SlideSpell } from "./spell.svelte";

export interface SlideSource {
  /** The slide shown; `null` when none is. */
  readonly slide: SlideId | null;
  /**
   * The layout or the theme shown instead of a slide, while it is edited; `null` (or
   * left out) when a slide is shown. Its elements are then those the frames and the
   * selection are about, and `page` is its page.
   */
  readonly design?: Container | null;
  /**
   * The layers of the slide and the click to draw them at, when it is viewed at a click of
   * its builds (clickView.ts); left out, the page is drawn.
   */
  readonly drawn?: { slide: Slide; held: HeldLayers; click: number } | null;
  /** Its page, once it has arrived. */
  readonly page: PageView | undefined;
  /**
   * That page, its pictures as large as a canvas `width` pixels wide shows them (width.ts says
   * why). A source without it has the page whole.
   */
  pageAt?(width: number): PageView | undefined;
  /** The frames of its elements, back to front. */
  readonly frames: ElementFrame[];
  /** Whether the presentation names sections, which a box of the outline lists; left out, it does. */
  readonly hasSections?: boolean;
  /** Whether a picture has a credit, which a list of them prints; left out, one has. */
  readonly hasCredits?: boolean;
  /** What is selected; `null` before the session has said. */
  readonly selection: SlideSelection | null;
  /** The size of the slides, in points. */
  readonly size: Size;
  /** The number of the state of the presentation: it grows with every change. */
  readonly revision: number;
  /** An element as the presentation has it now; `null` when it is not known. */
  element(id: ElementId): Element | null;
  /** Selects something else. */
  select(selection: SlideSelection): void;
  /** Shows the slide after (1) or before (-1), if there is one. A source without it shows one slide. */
  turn?(by: 1 | -1): void;
  /** Runs an editing command on what is selected. */
  run(command: SlideCommand): void;
  /**
   * What to draw of the caret and of the selected letters, when the selection is in the
   * text of an element of the slide shown; `null` otherwise.
   */
  readonly text: TextShown | null;
  /** Keeps what is typed behind the commands asked before it. A source without it has no commands. */
  readonly order?: InOrder;
  /** Sends a key or a click in the text of an element: the session moves the caret, types. */
  input(input: SlideInput): void;
  /**
   * What can complete a name being typed after `@` in a text (entries, acronyms). A source
   * without it offers nothing.
   */
  complete?(typed: string): Promise<Offer[]>;
  /** Where there are entries to cite, as the last answer to `complete` said. */
  readonly citable?: Citable;
  /**
   * Makes a picture given as bytes (base64) part of the presentation, and gives the
   * path an element names it by. A source without it takes no dropped pictures.
   */
  addPictureData?(name: string, data: string): Promise<string>;
  /** Adds the entries of a `.bib` file dropped on the canvas. A source without it takes none. */
  importBibEntries?(text: string): Promise<void>;
  /** The rank of the slide shown among the slides, for asking where its misspelled words are. */
  readonly rank?: number | null;
  /** Spelling: the misspelled words and the calls about them. A source without it shows none. */
  readonly spell?: SlideSpell;
  /** What the find bar found, marked on the slide. A source without it marks nothing. */
  readonly found?: SlideFinds;
  /** Resolves when the session next describes the selection; see `OpenPresentation.nextShown`. */
  nextShown?(patience?: number): Promise<void>;
}

/** A tool of paths: drawing one by hand or point by point, or editing the points of one. */
export type PathTool = "freehand" | "points" | "edit";

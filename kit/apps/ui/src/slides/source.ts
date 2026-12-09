// What the canvas needs of a presentation: the slide to show, the frames of its
// elements, what is selected, and a way to send selections and commands.
//
// The canvas knows nothing more of where these come from. decker Stage gives it its
// `OpenPresentation`; a drawing inside a document (a one-slide presentation with a
// session of its own) will give it the same.

import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { PageView } from "../wire/PageView";
import type { Size } from "../wire/Size";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideId } from "../wire/SlideId";
import type { SlideSelection } from "../wire/SlideSelection";

export interface SlideSource {
  /** The slide shown; `null` when none is. */
  readonly slide: SlideId | null;
  /** Its page, once it has arrived. */
  readonly page: PageView | undefined;
  /** The frames of its elements, back to front. */
  readonly frames: ElementFrame[];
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
  /** Runs an editing command on what is selected. */
  run(command: SlideCommand): void;
  /**
   * Says how to send what a field holds back (the text of a box being typed), so that
   * a save sends it first; `null` when the field goes away.
   */
  holdsUnsent(send: (() => void) | null): void;
}

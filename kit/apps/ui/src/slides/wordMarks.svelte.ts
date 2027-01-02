// What the canvas draws under some words of the slide shown: a wavy line under a misspelled one, a box behind what the
// find bar found. Which words they are is known for the whole presentation; where they are on the page is asked of the
// session, a moment after the page changed and never for each key.

import type { ElementFrame } from "../wire/ElementFrame";
import type { SlideSource } from "./source";
import { caretOf, frameOf, underlines, type Underline } from "./spelling";

/** A mark under some words, and the frame of the element they are in: it is drawn turned as the element is. */
export interface WordMark {
  line: Underline;
  frame: ElementFrame;
}

/** The marks of a canvas. */
export interface WordMarks {
  /** Under the misspelled words; none while spelling is off, or for a layout being edited. */
  readonly squiggles: WordMark[];
  /** Behind what the find bar found. */
  readonly finds: WordMark[];
}

/** How long after a change the places are asked, in milliseconds. What is found is looked at sooner than spelling. */
const AFTER_SPELLING = 120;
const AFTER_FINDING = 60;

/** Keeps the marks of what a canvas shows. Called while the canvas is being made, since it has effects. */
export function wordMarks(sourceOf: () => SlideSource): WordMarks {
  /** The lines of the slide shown, each with the frame of its element; a line of an element gone is left out. */
  const framed = (lines: Underline[]): WordMark[] =>
    lines.flatMap((line) => {
      const frame = frameOf(sourceOf().frames, line.element);
      return frame ? [{ line, frame }] : [];
    });

  const squiggles = $derived.by(() => {
    const { spell, design, slide, selection } = sourceOf();
    if (!spell?.on || design) return [];
    // The word being typed is not underlined: the caret is in it.
    return framed(underlines(spell.squiggles.filter((squiggle) => squiggle.slide === slide), caretOf(selection)));
  });
  $effect(() => {
    const { spell, rank, slide, design, revision } = sourceOf();
    // Read to be asked again at each change.
    void revision;
    if (!spell?.on || design || rank == null || slide === null) return;
    if (!spell.words.has(slide)) return;
    const timer = setTimeout(() => void spell.refresh(rank), AFTER_SPELLING);
    return () => clearTimeout(timer);
  });

  const finds = $derived.by(() => {
    const { found, design, slide } = sourceOf();
    if (!found || design) return [];
    return framed(underlines(found.finds.filter((find) => find.slide === slide), null));
  });
  $effect(() => {
    const { found, rank, design, revision } = sourceOf();
    void revision;
    if (!found?.query || design || rank == null) return;
    const timer = setTimeout(() => void found.refresh(rank), AFTER_FINDING);
    return () => clearTimeout(timer);
  });

  return {
    get squiggles() {
      return squiggles;
    },
    get finds() {
      return finds;
    },
  };
}

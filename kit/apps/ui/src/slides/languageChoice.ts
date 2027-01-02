// What choosing a language does in a presentation: for the selected words, for a whole text
// box, or for the presentation.
//
// The three are the three places a language can be set (a run, an element, the title block),
// nearest winning, as in a document (run, block, document).

import type { SlidesModel } from "../wire/SlidesModel";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideSelection } from "../wire/SlideSelection";
import { findElement } from "./model";

/** What a language is chosen for. */
export type SlideLanguageTarget = "selection" | "box" | "presentation";

/** The element a selection is about, when it is exactly one. */
export function boxOf(selection: SlideSelection | null): number | null {
  if (selection?.type === "Text") return selection.value.to.element;
  if (selection?.type === "Elements" && selection.value.elements.length === 1) return selection.value.elements[0]!;
  return null;
}

/**
 * The command for a choice: the words selected take the language as a style (a bare caret
 * takes it for what is typed next), a box takes it as an attribute, the presentation as its
 * title block's. `tag` `null` clears it (not for the presentation). `null` when there is
 * nothing to send it to.
 */
export function slideLanguageChange(
  target: SlideLanguageTarget,
  tag: string | null,
  selection: SlideSelection | null,
  model: SlidesModel | null,
): SlideCommand | null {
  if (target === "selection") {
    return selection?.type === "Text" ? { type: "Restyle", value: { type: "Language", value: tag } } : null;
  }
  if (target === "presentation") {
    if (!model || tag === null) return null;
    return { type: "SetMetadata", value: { ...model.meta, language: tag } };
  }
  const id = boxOf(selection);
  const element = id === null ? null : findElement(model, id);
  return element ? { type: "ChangeAttrs", value: { ...element.attrs, language: tag } } : null;
}

/**
 * The language a target has now of its own, which the list of languages ticks: `run` is that of the words
 * selected. `null` when it has none: it is in that of what is around it.
 */
export function languageSet(
  target: SlideLanguageTarget,
  selection: SlideSelection | null,
  run: string | null | undefined,
  model: SlidesModel | null,
): string | null {
  if (target === "selection") return run || null;
  if (target === "presentation") return model?.meta.language || "en";
  const id = boxOf(selection);
  return (id === null ? null : findElement(model, id)?.attrs.language) || null;
}

/**
 * The language at the caret, as the person should read it: that of the words, else of the
 * box, else of the presentation (`en` when it has none).
 */
export function languageAtCaret(run: string | null | undefined, box: string | null | undefined, presentation: string): string {
  return run || box || presentation || "en";
}

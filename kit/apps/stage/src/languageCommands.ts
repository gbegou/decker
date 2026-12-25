// The commands about language and spelling in decker Stage: the language of the selected
// words, of the text box and of the presentation, the underlining of misspelled words, and the
// jump to the next misspelled word.
//
// Kept apart from commands.ts so that each file stays short; `commandsOf` adds these to the
// registry with the others.

import type { Command } from "$ui/commands/registry";
import { boxOf, type SlideLanguageTarget } from "$ui/slides/languageChoice";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { caretOf, inOrder, stepFrom } from "$ui/slides/spelling";
import type { SlideSite } from "$ui/wire/SlideSite";

/** What these commands need from the window. */
export interface LanguageWindow {
  /** What the list of languages that shows is for, `null` when none shows. */
  language: SlideLanguageTarget | null;
}

/**
 * Moves the caret to the next (or previous) misspelled word: on its slide, in its text box or,
 * for the notes, by showing the slide (the notes field is typed in, not selected).
 */
export function gotoMisspelt(presentation: OpenPresentation, forward: boolean): void {
  const model = presentation.model;
  const list = inOrder(presentation.spell.words, model);
  const slide = presentation.slide;
  const position = caretOf(presentation.selection);
  const from = slide === null ? null : { slide, position };
  const found = stepFrom(list, from, forward, model);
  if (!found) return;
  const container = { type: "Slide" as const, value: found.slide };
  const site: SlideSite = found.site;
  if (site.type === "Notes") {
    presentation.select({ type: "Elements", value: { container, elements: [] } });
    return;
  }
  const at = { element: site.value.element, part: site.value.part, offset: found.start };
  presentation.select({ type: "Text", value: { from: at, to: at } });
}

export function languageCommands(presentation: OpenPresentation, window: LanguageWindow): Command[] {
  const misspelt = (): boolean => presentation.spell.on && presentation.spell.words.size > 0;
  return [
    {
      id: "languageSelection",
      enabled: () => presentation.selection?.type === "Text",
      run: () => (window.language = "selection"),
    },
    {
      id: "languageTextBox",
      enabled: () => boxOf(presentation.selection) !== null,
      run: () => (window.language = "box"),
    },
    { id: "languagePresentation", enabled: () => presentation.model !== null, run: () => (window.language = "presentation") },
    {
      id: "toggleSpelling",
      active: () => presentation.spell.on,
      run: () => presentation.spell.setOn(!presentation.spell.on),
      everywhere: true,
    },
    { id: "nextMisspelt", shortcut: "F7", enabled: misspelt, run: () => gotoMisspelt(presentation, true), everywhere: true },
    {
      id: "previousMisspelt",
      shortcut: "Shift+F7",
      enabled: misspelt,
      run: () => gotoMisspelt(presentation, false),
      everywhere: true,
    },
  ];
}

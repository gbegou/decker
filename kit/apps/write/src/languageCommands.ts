// The commands about language and spelling: the language of the selected words and of the
// paragraph, the underlining of misspelled words, and the next misspelled word (F7).
//
// Kept apart from commands.ts so that each file stays short; `commandsOf` adds these to the
// registry with the others.

import type { Command } from "$ui/commands/registry";
import type { LanguageTarget } from "$ui/document/languageChoice";
import { blockOf } from "$ui/document/languageChoice";
import type { OpenDocument } from "$ui/document/open.svelte";

/** What these commands need from the window. */
export interface LanguageWindow {
  /** What the list of languages that shows is for, `null` when none shows. */
  language: LanguageTarget | null;
  /**
   * Selects the next (or previous) misspelled word and opens its menu, with the suggestions:
   * F7 and Shift+F7. The window does it, since the menu is the window's.
   */
  gotoMisspelt: (forward: boolean) => void;
}

export function languageCommands(document: OpenDocument, window: LanguageWindow): Command[] {
  const spelling = (): boolean => document.spell.on;
  return [
    {
      id: "languageSelection",
      enabled: () => document.shown?.selection.type === "Text",
      run: () => (window.language = "selection"),
    },
    {
      id: "languageParagraph",
      enabled: () => blockOf(document.shown?.selection) !== null,
      run: () => (window.language = "paragraph"),
    },
    {
      id: "toggleSpelling",
      active: () => document.spell.on,
      run: () => document.spell.setOn(!document.spell.on),
      everywhere: true,
    },
    // Enabled with the underlining on: the session still answers "nothing is misspelled" when
    // the list is empty, which the status bar says.
    { id: "nextMisspelt", shortcut: "F7", enabled: spelling, run: () => window.gotoMisspelt(true), everywhere: true },
    {
      id: "previousMisspelt",
      shortcut: "Shift+F7",
      enabled: spelling,
      run: () => window.gotoMisspelt(false),
      everywhere: true,
    },
  ];
}

// The commands about language and spelling: the language of the selected words and of the
// paragraph, and the underlining of misspelt words.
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
}

export function languageCommands(document: OpenDocument, window: LanguageWindow): Command[] {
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
  ];
}

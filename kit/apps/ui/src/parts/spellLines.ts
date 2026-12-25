// The lines of a spelling menu, shared by the pages of a document and the canvas of a
// presentation: suggestions, then ignoring the word and adding it to the dictionary.
//
// What differs is only how a word is named for the calls (the `replace` given) and how the
// "ignore for good" line reads ("in this document", "in this presentation").

import type { Spell } from "../spelling/spell.svelte";
import type { Suggestion } from "../wire/Suggestion";
import { say } from "../words/words";
import type { Line } from "./ContextMenu.svelte";

/** What the lines need to know. */
export interface SpellMenu {
  /** The calls about words. */
  spell: Spell;
  /** The word found under the menu, `null` when there is none or it is right. */
  found: Suggestion | null;
  /** Replaces the word by a suggestion; throws when refused. */
  replace: (word: string) => Promise<void>;
  /** Says why something was refused. */
  refuse: (error: unknown) => void;
  /** What "ignore for good" is called: `spell.ignoreDocument` or `spell.ignorePresentation`. */
  scope: "spell.ignoreDocument" | "spell.ignorePresentation";
}

/** The lines for a misspelled word; none when there is no such word. */
export function spellLines({ spell, found, replace, refuse, scope }: SpellMenu): Line[] {
  if (!found?.misspelt) return [];
  const word = found.word;
  const lines: Line[] = [];
  if (found.suggestions.length === 0) lines.push({ label: say("spell.none"), enabled: false, name: "none" });
  for (const suggestion of found.suggestions.slice(0, 6)) {
    lines.push({ label: suggestion, name: "suggestion", run: () => void replace(suggestion).catch(refuse) });
  }
  lines.push(
    { label: say("spell.ignoreOnce"), rule: true, name: "ignoreOnce", run: () => void spell.ignoreOnce(word).catch(refuse) },
    { label: say(scope), name: "ignoreDocument", run: () => void spell.ignoreInDocument(word).catch(refuse) },
    { label: say("spell.add"), name: "add", run: () => void spell.addToDictionary(word).catch(refuse) },
  );
  return lines;
}

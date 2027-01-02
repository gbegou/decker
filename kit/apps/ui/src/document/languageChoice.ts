// What choosing a language does: for the selected words, or for the paragraph.

import type { Command } from "../wire/Command";
import type { Input } from "../wire/Input";
import type { Selection } from "../wire/Selection";

/** What a language is chosen for. */
export type LanguageTarget = "selection" | "paragraph";

/**
 * The block the selection is in, or is: where a paragraph's language is set. `null` when
 * nothing is selected.
 */
export function blockOf(selection: Selection | undefined): number | null {
  if (selection?.type === "Block") return selection.value;
  if (selection?.type === "Text") return selection.value.focus.block;
  return null;
}

/**
 * What to send for a choice: the words selected take it as a style (a bare caret takes
 * it for what is typed next), a paragraph takes it as a command. `tag` `null` clears it.
 * `null` when there is nothing to send it to.
 */
export function languageChange(
  target: LanguageTarget,
  tag: string | null,
  selection: Selection | undefined,
): { input: Input } | { command: Command } | null {
  if (target === "selection") {
    return selection?.type === "Text" ? { input: { type: "Style", value: { type: "Language", value: tag } } } : null;
  }
  const block = blockOf(selection);
  return block === null ? null : { command: { type: "SetBlockLanguage", value: { block, language: tag } } };
}

/**
 * The language a target has now of its own, which the list of languages ticks: `run` is that of the words
 * selected, `paragraph` that of the paragraph or its section. `null` when it has none.
 */
export function languageSet(target: LanguageTarget, run: string | null | undefined, paragraph: string | null | undefined): string | null {
  return (target === "selection" ? run : paragraph) || null;
}

/**
 * The language at the caret, as the person should read it: that of the words, else of the
 * paragraph or its section, else of the document (`en` when it has none).
 */
export function languageAt(run: string | null | undefined, paragraph: string | null | undefined, document: string): string {
  return run || paragraph || document || "en";
}

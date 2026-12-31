// Gives the words of the interface in the language of the person.
//
// The English is in the table (en.ts); the other languages are files (language.svelte.ts). A text that a language does
// not have yet is shown in English.

import { chosen } from "./catalog";
import { en, type Name } from "./en";
import { CHOICE, HOLE } from "./holes";
import type { Kind } from "./kinds";
import { catalog } from "./language.svelte";

/** The forms of a word after a number, in English. */
const english = new Intl.PluralRules("en");

/** The holes that hold a sentence of the Rust side, which has a language too. */
const SENTENCES = new Set(["why", "reason", "step"]);

/** Whether this window is of slides: a shared text then speaks of a presentation. */
let slides = false;

/**
 * Says that this window is of slides (or not, for the page of the manual, which reads the words
 * of all). Called once, before anything is drawn.
 */
export function speakOfSlides(yes = true): void {
  slides = yes;
}

/** The text of a name here: the one for slides (presentation.ts) in a window of slides, if there is one. */
function textOf(name: Name): { text: string; plural: Intl.PluralRules } {
  const ofSlides = `${name}@slides`;
  const here = slides && known(ofSlides) ? ofSlides : name;
  const { text } = en[here];
  const own = catalog();
  const translated = own?.text(here, text);
  return own && translated ? { text: translated, plural: own.plural } : { text, plural: english };
}

/**
 * The words with a name, with `{holes}` filled: `say("status.pages", { count: 3 })`.
 *
 * A hole with several words chooses one by its number: `{count|page|pages}` is "page" for 1
 * and "pages" for anything else, so that nothing ever says "1 pages". The language decides
 * what counts as one: 0 is plural in English and singular in French.
 *
 * A sentence is one text with holes, never two texts joined by a component: another language
 * may put the words in another order.
 */
export function say(name: Name, values: Record<string, string | number> = {}): string {
  const { text, plural } = textOf(name);
  return text
    .replace(CHOICE, (_, key: string, words: string) => chosen(plural, Number(values[key]), words))
    .replace(HOLE, (hole, key: string) => {
      const value = values[key];
      return typeof value === "string" && SENTENCES.has(key) ? told(value) : String(value ?? hole);
    });
}

/**
 * A sentence of the Rust side (a problem, why something was refused, the name of a step) in the language of the
 * person. What is not one of its sentences comes back as it is, so it may be given any text.
 */
export function told(sentence: string): string {
  return catalog()?.sentence(sentence) ?? sentence;
}

/** Whether there is a text with this name, for names made from the data (a field of BibTeX). */
export function known(name: string): name is Name {
  return name in en;
}

/** What a text is: a label, a command, an explanation… */
export function kindOf(name: Name): Kind {
  return en[name].kind;
}

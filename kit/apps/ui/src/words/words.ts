// Gives the words of the interface in the language of the person.
//
// English only for now; the place where another language is chosen is here: its table, and
// its tag, which decides the plural forms.

import { en, type Name } from "./en";
import type { Kind } from "./kinds";

/** The language of the table, for its plural forms. */
const language = "en";
const plural = new Intl.PluralRules(language);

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
  return en[name].text
    .replace(/\{(\w+)\|([^|{}]*)\|([^|{}]*)\}/g, (_, key: string, one: string, many: string) =>
      plural.select(Number(values[key])) === "one" ? one : many,
    )
    .replace(/\{(\w+)\}/g, (hole, key: string) => String(values[key] ?? hole));
}

/** Whether there is a text with this name, for names made from the data (a field of BibTeX). */
export function known(name: string): name is Name {
  return name in en;
}

/** What a text is: a label, a command, an explanation… */
export function kindOf(name: Name): Kind {
  return en[name].kind;
}

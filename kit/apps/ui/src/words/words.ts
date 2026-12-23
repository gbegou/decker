// Gives the words of the interface in the language of the person.
//
// English only for now; the place where another language is chosen is here.

import { en, type Words } from "./en";

const table: Words = en;

/**
 * The words with a name, with `{holes}` filled: `say("status.pages", { count: 3 })`.
 *
 * A hole with two words chooses one by its number: `{count|page|pages}` is "page" for 1 and
 * "pages" for anything else, so that nothing ever says "1 pages".
 */
export function say(name: keyof Words, values: Record<string, string | number> = {}): string {
  return table[name]
    .replace(/\{(\w+)\|([^|{}]*)\|([^|{}]*)\}/g, (_, key: string, one: string, many: string) => (Number(values[key]) === 1 ? one : many))
    .replace(/\{(\w+)\}/g, (hole, key: string) => String(values[key] ?? hole));
}

// Gives the words of the interface in the language of the person.
//
// English only for now; the place where another language is chosen is here.

import { en, type Words } from "./en";

const table: Words = en;

/**
 * The words with a name, with `{holes}` filled: `say("status.pages", { count: 3 })`.
 */
export function say(name: keyof Words, values: Record<string, string | number> = {}): string {
  return table[name].replace(/\{(\w+)\}/g, (hole, key: string) => String(values[key] ?? hole));
}

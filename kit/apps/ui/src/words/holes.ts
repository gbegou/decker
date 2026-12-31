// The holes of a text of the interface: `{name}`, and `{count|page|pages}`, which chooses a word by a number.

/** A hole with several words, and one with a value. */
export const CHOICE = /\{(\w+)((?:\|[^|{}]*){2,})\}/g;
export const HOLE = /\{(\w+)\}/g;

const namesOf = (text: string, holes: RegExp): string[] => [...new Set([...text.matchAll(holes)].map((found) => found[1]!))].sort();

/**
 * Whether a translation can take the place of the English: it shows the same values, and chooses words only by a
 * value the English has. Choosing is free: a language may need it where English does not. The end of an English
 * word (`place{2}`, in sentences of the Rust side) may be left out.
 */
export function fits(text: string, english: string): boolean {
  const all = namesOf(english, HOLE);
  const known = [...all, ...namesOf(english, CHOICE)];
  const shown = namesOf(text, HOLE);
  const needed = all.filter((name) => !new RegExp(`\\p{L}\\{${name}\\}`, "u").test(english));
  if (!shown.every((name) => all.includes(name)) || !needed.every((name) => shown.includes(name))) return false;
  // What is left between braces once the holes are out is a hole that was badly written.
  const rest = (from: string): string => from.replace(CHOICE, "").replace(HOLE, "").replace(/[^{}]/g, "");
  return namesOf(text, CHOICE).every((name) => known.includes(name)) && rest(text) === rest(english);
}

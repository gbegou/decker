// The search of every list of a library: which entries have the words typed.

import { fold } from "../parts/bibliography/keywords";

/** The entries that have every word of `query` somewhere in `textOf` them; capitals and accents do not count. */
export function matching<T>(entries: T[], query: string, textOf: (entry: T) => string): T[] {
  const words = fold(query).split(/\s+/).filter((word) => word !== "");
  if (words.length === 0) return entries;
  return entries.filter((entry) => {
    const text = fold(textOf(entry));
    return words.every((word) => text.includes(word));
  });
}

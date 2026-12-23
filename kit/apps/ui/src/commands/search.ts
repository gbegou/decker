// Finding a command by a few typed letters, for the command palette.

/** Something with a name to search in. */
export interface Named {
  name: string;
}

/** A name as it is compared: without case, spaces and the "…" that says a question follows. */
const bare = (text: string) => text.toLowerCase().replace(/[\s…]+/g, "");

/**
 * How well a name answers what was typed: lower is better, `null` is no match.
 *
 * The typed letters must appear in the name in order, not necessarily side by side
 * ("expdf" finds "Export as PDF"). The name typed whole comes first, whatever longer name
 * starts like it ("table" is "Table…" before "Table of contents"), then a name that starts
 * with what was typed, then one that has it from the start of a word, then anywhere, then the
 * others.
 */
export function score(name: string, typed: string): number | null {
  const [hay, needle] = [bare(name), bare(typed)];
  if (needle === "") return 0;
  if (hay === needle) return 0;
  if (hay.startsWith(needle)) return 1;
  const words = name.toLowerCase().split(/\s+/);
  if (words.some((_, first) => bare(words.slice(first).join("")).startsWith(needle))) return 2;
  if (hay.includes(needle)) return 3;
  let at = 0;
  for (const letter of needle) {
    at = hay.indexOf(letter, at);
    if (at < 0) return null;
    at += 1;
  }
  return 4;
}

/** The items whose name answers what was typed, the best first, otherwise in their order. */
export function matching<Item extends Named>(items: readonly Item[], typed: string): Item[] {
  const scored = items.flatMap((item, rank) => {
    const found = score(item.name, typed);
    return found === null ? [] : [{ item, found, rank }];
  });
  scored.sort((a, b) => a.found - b.found || a.rank - b.rank);
  return scored.map((entry) => entry.item);
}

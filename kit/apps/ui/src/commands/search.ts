// Finding a command by a few typed letters, for the command palette.

/** Something with a name to search in. */
export interface Named {
  name: string;
  /** Other words for it: what the same thing is called elsewhere (otherWords.ts). */
  also?: readonly string[];
}

/** A name as it is compared: without case, spaces and the "…" that says a question follows. */
const bare = (text: string) => text.toLowerCase().replace(/[\s…]+/g, "");

/**
 * How well a name answers what was typed: lower is better, `null` is no match.
 *
 * The typed letters must appear in the name in order, not necessarily side by side
 * ("expdf" finds "Export as PDF"). The name typed whole comes first, whatever longer name
 * starts like it ("table" is "Table…" before "Table of contents"), then a name that starts
 * with what was typed, then one that has it from the start of a word, then anywhere; the
 * scattered letters come last (`SCATTERED`).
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
  return SCATTERED;
}

/** The score of a name that only has the letters typed, here and there. */
const SCATTERED = 5;

/** The other word of an item that starts with what was typed: said beside its name. */
export function otherWord(item: Named, typed: string): string | undefined {
  const needle = bare(typed);
  return needle === "" ? undefined : item.also?.find((word) => bare(word).startsWith(needle));
}

/** How well an item answers what was typed. Its other words count after its name, and before scattered letters. */
function scoreOf(item: Named, typed: string): number | null {
  const named = score(item.name, typed);
  if (named !== null && named < SCATTERED) return named;
  return otherWord(item, typed) ? SCATTERED - 1 : named;
}

/** The items whose name, or another word for them, answers what was typed, the best first, otherwise in their order. */
export function matching<Item extends Named>(items: readonly Item[], typed: string): Item[] {
  const scored = items.flatMap((item, rank) => {
    const found = scoreOf(item, typed);
    return found === null ? [] : [{ item, found, rank }];
  });
  scored.sort((a, b) => a.found - b.found || a.rank - b.rank);
  return scored.map((entry) => entry.item);
}

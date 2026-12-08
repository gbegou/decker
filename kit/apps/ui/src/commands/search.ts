// Finding a command by a few typed letters, for the command palette.

/** Something with a name to search in. */
export interface Named {
  name: string;
}

/**
 * How well a name answers what was typed: lower is better, `null` is no match.
 *
 * The typed letters must appear in the name in order, not necessarily side by side
 * ("expdf" finds "Export as PDF"). A name that starts with what was typed comes first,
 * then one where a word starts with it, then the others.
 */
export function score(name: string, typed: string): number | null {
  const [hay, needle] = [name.toLowerCase(), typed.toLowerCase().replace(/\s+/g, "")];
  if (needle === "") return 0;
  if (hay.startsWith(needle)) return 0;
  if (hay.split(/\s+/).some((word) => word.startsWith(needle))) return 1;
  let at = 0;
  for (const letter of needle) {
    at = hay.indexOf(letter, at);
    if (at < 0) return null;
    at += 1;
  }
  return 2;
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

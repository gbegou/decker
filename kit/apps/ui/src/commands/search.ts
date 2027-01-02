// Finding a command by a few typed letters, for the command palette.

/** Something with a name to search in. */
export interface Named {
  name: string;
  /** Other words for it: what the same thing is called elsewhere (otherWords.ts). */
  also?: readonly string[];
  /** The words it comes first for, whatever else has them in its name (otherWords.ts). */
  first?: readonly string[];
  /** Whether letters here and there are not enough to find it: a title has all of them somewhere. */
  isWhole?: boolean;
  /**
   * Whether it is a setting of a panel (`document/settings.ts`): there are a hundred, whose names have common words. They
   * come after the commands whose name has what was typed: "pdf" is for exporting before it is for links.
   */
  isSetting?: boolean;
}

/** Somewhere to go, among the commands: a slide, a macro. */
export interface Place {
  key: string;
  name: string;
  /** What to know before going there, at the end of its line, which is then pale. */
  aside?: string;
  /** What it is of, at the end of its line: the menu of a macro. */
  note?: string;
  /** Whether it is a setting (`Named`). */
  isSetting?: boolean;
  go: () => void;
}

/** A name as it is compared: without case, accents, spaces and the "…" that says a question follows. */
const bare = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}+/gu, "")
    .toLowerCase()
    .replaceAll("’", "'")
    .replace(/[\s…]+/g, "");

/**
 * How well a name answers what was typed: lower is better, `null` is no match.
 *
 * The typed letters must appear in the name in order, not necessarily side by side
 * ("expdf" finds "Export as PDF"). The name typed whole comes first, in the plural
 * too, whatever longer name starts like it ("table" is "Table…" before "Table of contents", "notation" is
 * "Notations" before "Notation library"), then a name that starts
 * with what was typed, then one that has it from the start of a word, then anywhere; the
 * scattered letters come last (`SCATTERED`).
 */
export function score(name: string, typed: string): number | null {
  const [hay, needle] = [bare(name), bare(typed)];
  if (needle === "") return 0;
  if (hay === needle || hay === `${needle}s`) return 0;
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

/** The other word an item was found by, when its own name is not what answers what was typed. */
export function foundBy(item: Named, typed: string): string | undefined {
  const named = score(item.name, typed);
  return named !== null && named < SCATTERED ? undefined : otherWord(item, typed);
}

/** How many letters of a word an item comes first for are enough: with fewer, every name is still possible. */
const FIRST_LETTERS = 3;

/** Whether an item comes before all others for what was typed: the start of one of its words, or that word in the plural. */
function comesFirst(item: Named, typed: string): boolean {
  const needle = bare(typed);
  return needle.length >= FIRST_LETTERS && (item.first ?? []).some((word) => bare(word).startsWith(needle) || needle === `${bare(word)}s`);
}

/** The score of a setting whose whole name was typed: after a name with a word that starts so, before one that has it inside. */
const OWN_NAME = 2.5;

/** How well an item answers what was typed. Its other words count after its name, and before scattered letters. */
function scoreOf(item: Named, typed: string): number | null {
  if (comesFirst(item, typed)) return -1;
  const named = score(item.name, typed);
  // A setting typed whole is what was looked for, unless a command has a word that starts so.
  if (item.isSetting && named !== null) return named === 0 ? OWN_NAME : SCATTERED - 0.25 + named / 100;
  if (named !== null && named < SCATTERED) return named;
  const other = otherWord(item, typed);
  if (other === undefined) return named;
  // A word typed whole before one that only starts so: "author" is that of the document, not the "author name" of the settings.
  return bare(other) === bare(typed) ? SCATTERED - 1 : SCATTERED - 0.5;
}

/** The items whose name, or another word for them, answers what was typed, the best first, otherwise in their order. */
export function matching<Item extends Named>(items: readonly Item[], typed: string): Item[] {
  const scored = items.flatMap((item, rank) => {
    const found = scoreOf(item, typed);
    const whole = item.isWhole && (score(item.name, typed) ?? SCATTERED) >= SCATTERED;
    return found === null || whole ? [] : [{ item, found, rank }];
  });
  scored.sort((a, b) => a.found - b.found || a.rank - b.rank);
  return scored.map((entry) => entry.item);
}

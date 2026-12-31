// The translations of the interface in one language, read from its file (`languages/fr.po`).
//
// A text of the English table is found by its name. The Rust side has no table: it says English sentences
// made with values ("Could not save “tank.dkw”: the disk is full."). The file has them as they are in the
// code, with holes ("Could not save “{1}”: {2}."), and `sentence` finds the one a text was made from.

import { CHOICE, fits, HOLE } from "./holes";
import { readPo } from "./po";

/** An English sentence with holes, cut at them, and its translation. */
interface Pattern {
  /** What is around the holes: one more than there are holes. */
  pieces: string[];
  holes: string[];
  text: string;
}

/** How deep a sentence may be inside another, and how many are remembered. */
const DEEPEST = 4;
const REMEMBERED = 500;

/**
 * The holes that only hold one kind of value: a number, the name of an app. "{count} pages" is not found in "some pages",
 * nor "About {app}" in a title such as "About tides".
 */
const HOLDS: Record<string, RegExp> = { count: /^\d+$/, app: /^decker/ };

/** The values an English sentence was made with, when it was made from this one. */
function valuesOf(said: string, { pieces, holes }: Pattern): string[] | null {
  const first = pieces[0]!;
  const last = pieces.at(-1)!;
  if (holes.length === 0) return said === first ? [] : null;
  if (!said.startsWith(first) || !said.endsWith(last) || said.length < first.length + last.length) return null;
  const values: string[] = [];
  let from = first.length;
  for (const piece of pieces.slice(1, -1)) {
    const at = piece === "" ? -1 : said.indexOf(piece, from);
    if (at < 0) return null;
    values.push(said.slice(from, at));
    from = at + piece.length;
  }
  if (from > said.length - last.length) return null;
  values.push(said.slice(from, said.length - last.length));
  return holes.every((hole, rank) => HOLDS[hole]?.test(values[rank]!) ?? true) ? values : null;
}

export class Catalog {
  private texts = new Map<string, string>();
  /** The texts known to fit their English. */
  private fitting = new Set<string>();
  private patterns: Pattern[] = [];
  private known = new Map<string, string>();
  /** What decides the form of a word after a number. */
  readonly plural: Intl.PluralRules;

  constructor(
    /** The tag of the language: "fr". */
    readonly language: string,
    file: string,
  ) {
    this.plural = new Intl.PluralRules(language);
    for (const { name, english, text } of readPo(file)) {
      if (text === "" || (name === null && english === "")) continue;
      if (name !== null) this.texts.set(name, text);
      else if (fits(text, english)) {
        const parts = english.split(/\{(\w+)\}/);
        this.patterns.push({ pieces: parts.filter((_, rank) => rank % 2 === 0), holes: parts.filter((_, rank) => rank % 2 === 1), text });
      }
    }
    // The one that says most of a sentence is the one it was made from.
    const said = ({ pieces }: Pattern): number => pieces.join("").length;
    this.patterns.sort((one, other) => said(other) - said(one));
  }

  /** The translation of a text of the table; `null` when there is none that fits the English of now. */
  text(name: string, english: string): string | null {
    const text = this.texts.get(name);
    if (text === undefined || this.fitting.has(name)) return text ?? null;
    if (!fits(text, english)) return null;
    this.fitting.add(name);
    return text;
  }

  /** A sentence of the Rust side in this language; as it is when it is not known. */
  sentence(said: string): string {
    let found = this.known.get(said);
    if (found === undefined) {
      found = this.translated(said, 0) ?? said;
      if (this.known.size >= REMEMBERED) this.known.clear();
      this.known.set(said, found);
    }
    return found;
  }

  private translated(said: string, depth: number): string | null {
    if (depth > DEEPEST || !/\p{L}{2}/u.test(said)) return null;
    // One word with a capital inside a sentence is a name: a file called "Copy".
    if (depth > 0 && /^\p{Lu}\S*$/u.test(said)) return null;
    return this.whole(said, depth) ?? this.withoutStop(said, depth) ?? this.withStop(said, depth) ?? this.inParts(said, depth);
  }

  private whole(said: string, depth: number): string | null {
    for (const pattern of this.patterns) {
      const values = valuesOf(said, pattern);
      if (!values) continue;
      return pattern.text
        .replace(CHOICE, (_, name: string, words: string) => this.word(Number(values[pattern.holes.indexOf(name)]), words))
        .replace(HOLE, (hole, name: string) => {
          const value = values[pattern.holes.indexOf(name)];
          return value === undefined ? hole : (this.translated(value, depth + 1) ?? value);
        });
    }
    return null;
  }

  /** A sentence whose last sign was added to words that have none: "the disk is full" and ".". */
  private withoutStop(said: string, depth: number): string | null {
    if (!said.endsWith(".")) return null;
    const words = this.whole(said.slice(0, -1), depth);
    return words && `${words}.`;
  }

  /** Words whose stop is that of the sentence around them. */
  private withStop(said: string, depth: number): string | null {
    const words = depth > 0 ? this.whole(`${said}.`, depth) : null;
    return words?.endsWith(".") ? words.slice(0, -1) : null;
  }

  /** Several sentences, one after the other: each is looked for, the longest runs first. */
  private inParts(said: string, depth: number): string | null {
    const cuts = [...said.matchAll(/(?<=[.!?])\s+(?=[\p{Lu}“"\d])|\n+/gu)];
    for (const cut of cuts.reverse()) {
      const start = this.whole(said.slice(0, cut.index), depth);
      const rest = said.slice(cut.index + cut[0].length);
      const end = this.translated(rest, depth + 1);
      if (start !== null || (end !== null && cuts.length === 1)) return `${start ?? said.slice(0, cut.index)}${cut[0]}${end ?? rest}`;
    }
    return null;
  }

  private word(count: number, words: string): string {
    return chosen(this.plural, count, words);
  }
}

/**
 * The word for a number, of those of a hole (`|page|pages`). With two, the first is for one and the second for the rest;
 * with more, they are in the order of the forms of the language: zero, one, two, few, many, other.
 */
export function chosen(plural: Intl.PluralRules, count: number, words: string): string {
  const all = words.split("|").slice(1);
  const form = plural.select(count);
  if (all.length === 2) return all[form === "one" ? 0 : 1]!;
  const order = ["zero", "one", "two", "few", "many", "other"].filter((one) => plural.resolvedOptions().pluralCategories.includes(one as Intl.LDMLPluralRule));
  return all[Math.min(order.indexOf(form), all.length - 1)]!;
}

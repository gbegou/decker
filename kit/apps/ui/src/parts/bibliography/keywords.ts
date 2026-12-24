// The logic of keywords in the panel, without a window: matching what is typed against the
// keywords already used, reading and writing the `keywords` field, and the filter by
// keywords. Parsing the field, near-duplicates and renaming are done in Rust
// (`decker-science`, `bib/keywords.rs`); what is here is what must happen while typing.

import type { KeywordCount } from "../../wire/KeywordCount";

/** A text without capitals or accents, as the Rust side folds it: `Écoulement` is `ecoulement`. */
export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Several lists of keywords with counts as one, by spelling, the most used first. */
export function mergeKnown(...lists: KeywordCount[][]): KeywordCount[] {
  const counts = new Map<string, number>();
  for (const list of lists) for (const row of list) counts.set(row.keyword, (counts.get(row.keyword) ?? 0) + row.count);
  const rows = [...counts].map(([keyword, count]) => ({ keyword, count }));
  return rows.sort((a, b) => b.count - a.count || a.keyword.localeCompare(b.keyword));
}

/**
 * The keywords to suggest for what is typed: those that contain it (case and accents do not
 * count), those that start with it first, without those already chosen.
 */
export function suggest(typed: string, known: KeywordCount[], chosen: string[], limit = 8): string[] {
  const wanted = fold(typed.trim());
  if (wanted === "") return [];
  const taken = new Set(chosen.map(fold));
  const found = known.map((row) => row.keyword).filter((word) => fold(word).includes(wanted) && !taken.has(fold(word)));
  const starts = found.filter((word) => fold(word).startsWith(wanted));
  return [...starts, ...found.filter((word) => !starts.includes(word))].slice(0, limit);
}

/** The spelling to use for what was typed: the one already in use when there is one, so that no variant is made. */
export function spellingFor(typed: string, known: KeywordCount[]): string {
  const text = typed.trim();
  return known.find((row) => fold(row.keyword) === fold(text))?.keyword ?? text;
}

/** The keywords with `word` added, unless it is empty or already there (case and accents aside). */
export function withKeyword(items: string[], word: string): string[] {
  const text = word.trim();
  if (text === "" || items.some((item) => fold(item) === fold(text))) return items;
  return [...items, text];
}

/** What stands between two keywords in a field's text: the first comma or semicolon with the spaces after it. */
export function separatorOf(value: string): string | null {
  return /[,;][ \t]*/.exec(value)?.[0] ?? null;
}

/** The value of a `keywords` field: the keywords joined with the separator the file uses. */
export function joinKeywords(items: string[], separator: string): string {
  return items.join(separator);
}

/** Whether an entry has every one of the keywords chosen as a filter (case and accents do not count). */
export function hasKeywords(entry: { keywords: string[] }, chosen: string[]): boolean {
  const own = new Set(entry.keywords.map(fold));
  return chosen.every((word) => own.has(fold(word)));
}

/** The entries that have all the keywords chosen; all of them when none is. */
export function byKeywords<T extends { keywords: string[] }>(entries: T[], chosen: string[]): T[] {
  return chosen.length === 0 ? entries : entries.filter((entry) => hasKeywords(entry, chosen));
}

/** The keywords toggled in a filter: added when absent, removed when present. */
export function toggled(chosen: string[], word: string): string[] {
  return chosen.includes(word) ? chosen.filter((one) => one !== word) : [...chosen, word];
}

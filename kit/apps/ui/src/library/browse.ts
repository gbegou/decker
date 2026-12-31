// What the window of a bibliography shows and how it is walked through, without a window: the
// filters at the side, the entries chosen, the fields compared before they are taken.

import type { BibEntryRow } from "../wire/BibEntryRow";
import type { BibEntryField } from "../wire/BibEntryField";
import type { BibEntries } from "../wire/BibEntries";

/** What the list is reduced to. */
export type Filter =
  | { type: "all" | "incomplete" | "unread" | "duplicates" }
  | { type: "kind" | "keyword"; value: string }
  /** The entries a document cites. */
  | { type: "cited"; place: string; name: string; keys: string[] };

/** Whether two filters are the same one. */
export function isSame(one: Filter, other: Filter): boolean {
  if (one.type === "cited" || other.type === "cited") return one.type === "cited" && other.type === "cited" && one.place === other.place;
  const value = (filter: Filter): string => ("value" in filter ? filter.value : "");
  return one.type === other.type && value(one) === value(other);
}

/** Whether an entry has a PDF and no summary yet. */
export const isToRead = (entry: BibEntryRow): boolean => entry.summary === "" && (entry.attached[0] ?? "").toLowerCase().endsWith(".pdf");

/** The entries a filter keeps; copies of one entry stand beside each other. */
export function reduced(entries: BibEntries, filter: Filter): BibEntryRow[] {
  const all = entries.entries;
  switch (filter.type) {
    case "all":
      return all;
    case "incomplete":
      return all.filter((entry) => entry.missing.length > 0);
    case "unread":
      return all.filter(isToRead);
    case "duplicates":
      return entries.duplicates.flatMap((group) => all.filter((entry) => group.includes(entry.key)));
    case "kind":
      return all.filter((entry) => entry.kind === filter.value);
    case "keyword":
      return all.filter((entry) => entry.keywords.includes(filter.value));
    case "cited":
      return all.filter((entry) => filter.keys.includes(entry.key));
  }
}

/** The types of the entries, each with how many have it, the most used first. */
export function kindsOf(entries: BibEntryRow[]): [string, number][] {
  const counts = new Map<string, number>();
  for (const entry of entries) counts.set(entry.kind, (counts.get(entry.kind) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/** The entries chosen: those that are, where the keyboard is, where a stretch started. */
export interface Chosen {
  keys: string[];
  /** The entry the keyboard is on; the last one chosen. */
  at: string | null;
  /** Where a stretch chosen with Shift starts. */
  from: string | null;
}

/** Nothing chosen. */
export const NOTHING: Chosen = { keys: [], at: null, from: null };

/** One entry chosen. */
export const only = (key: string): Chosen => ({ keys: [key], at: key, from: key });

/** The keys from one entry to another, in the order they are listed. */
function stretch(listed: string[], from: string, to: string): string[] {
  const [a, b] = [listed.indexOf(from), listed.indexOf(to)];
  if (a < 0 || b < 0) return [to];
  return listed.slice(Math.min(a, b), Math.max(a, b) + 1);
}

/** What a click on an entry chooses: it alone, up to it with Shift, it too or no more with Ctrl. */
export function clicked(chosen: Chosen, listed: string[], key: string, how: { extend: boolean; add: boolean }): Chosen {
  if (how.extend && chosen.from) return { keys: stretch(listed, chosen.from, key), at: key, from: chosen.from };
  if (!how.add) return only(key);
  const keys = chosen.keys.includes(key) ? chosen.keys.filter((one) => one !== key) : [...chosen.keys, key];
  return { keys, at: key, from: key };
}

/** How many entries Page Up and Page Down pass. */
const PAGE = 10;

/**
 * Where a key of the keyboard goes in the list; `null` for a key that does not move. `across` is how many entries stand
 * side by side, for a list of cards: up and down then pass a line of them, left and right one.
 */
export function moved(chosen: Chosen, listed: string[], key: string, extend: boolean, across: number | null = null): Chosen | null {
  if (listed.length === 0) return null;
  const here = chosen.at === null ? -1 : listed.indexOf(chosen.at);
  const last = listed.length - 1;
  const line = across ?? 1;
  const places: Record<string, number> = {
    ArrowDown: here < 0 ? 0 : here + line,
    ArrowUp: here < 0 ? 0 : here - line,
    ...(across === null ? {} : { ArrowRight: here + 1, ArrowLeft: here < 0 ? 0 : here - 1 }),
    PageDown: here + PAGE,
    PageUp: here - PAGE,
    Home: 0,
    End: last,
  };
  const wanted = places[key];
  if (wanted === undefined) return null;
  // Above the first line of cards there is nothing: the first card is not above the third.
  if (line > 1 && key === "ArrowUp" && wanted < 0) return chosen;
  const next = listed[Math.min(last, Math.max(0, wanted))] ?? "";
  return clicked(chosen, listed, next, { extend, add: false });
}

/** The part of a long list that is drawn: the rows in view and some beyond. */
export function drawn(count: number, height: number, scrolled: number, seen: number): { start: number; end: number } {
  const beyond = 8;
  const start = Math.max(0, Math.floor(scrolled / height) - beyond);
  return { start, end: Math.min(count, Math.ceil((scrolled + seen) / height) + beyond) };
}

/** A field to be decided: what the entry has, what is offered, whether it is taken. */
export interface Comparison {
  name: string;
  now: string;
  value: string;
  take: boolean;
}

/** The values as they are compared: how a value is written does not count, what it says does. */
const said = (value: string): string => value.replace(/[{}]/g, "").replace(/\s+/g, " ").trim();

/**
 * What is offered beside what is there. A field that says the same is left out; one that is empty
 * now is taken unless the person says no; one that would be replaced waits for a yes.
 */
export function compared(now: BibEntryField[], offered: { name: string; value: string }[]): Comparison[] {
  return offered.flatMap(({ name, value }) => {
    const here = now.find((field) => field.name === name)?.value ?? "";
    if (value.trim() === "" || said(here) === said(value)) return [];
    return [{ name, now: here, value, take: here.trim() === "" }];
  });
}

/** The fields the person took, as they left them. A year in digits is written as a number. */
export function takenOf(rows: Comparison[]): BibEntryField[] {
  return rows.filter((row) => row.take).map(({ name, value }) => ({ name, value, raw: name === "year" && /^\d{1,4}$/.test(value.trim()) }));
}

/** The entry several records of one work become: the first one's fields, then what only others have. */
export function mergedFields(into: BibEntryRow, others: BibEntryRow[]): { name: string; value: string }[] {
  const offered = new Map<string, string>();
  for (const field of others.flatMap((entry) => entry.fields)) {
    if (!offered.has(field.name) && field.value.trim() !== "") offered.set(field.name, field.value);
  }
  const files = [...new Set([into, ...others].flatMap((entry) => entry.fields.filter((field) => field.name === "file").map((field) => field.value)))];
  // Files and keywords add up: neither record is wrong.
  if (files.length > 1) offered.set("file", files.join(";"));
  return [...offered].map(([name, value]) => ({ name, value }));
}

/** An identifier in a pasted text, when the text is little more than one: a DOI or an arXiv id. */
export function identifierIn(text: string): string | null {
  const one = text.trim();
  if (one.length > 200 || /\s/.test(one.replace(/^(doi|arxiv):\s*/i, ""))) return null;
  const found = /(10\.\d{4,9}\/\S+)|(?:arxiv(?:\.org\/(?:abs|pdf)\/|:\s*))(\S+)|^(\d{4}\.\d{4,5}(?:v\d+)?)$/i.exec(one);
  return found ? (found[1] ?? found[2] ?? found[3] ?? null) : null;
}

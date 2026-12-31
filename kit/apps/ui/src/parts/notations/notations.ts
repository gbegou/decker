// The logic of the notation manager, without a window: how the list is searched and
// grouped, what a name may be, what is put in the text for an entry, and which lines of a
// preamble review are taken. The panel (`Notations.svelte`) only draws it.

import { matching } from "../../library/search";
import type { KeywordCount } from "../../wire/KeywordCount";
import { hasKeywords, mergeKnown } from "../bibliography/keywords";
import type { EntryEdit } from "../../wire/EntryEdit";
import type { EntryKind } from "../../wire/EntryKind";
import type { GroupRow } from "../../wire/GroupRow";
import type { LibraryNotation } from "../../wire/LibraryNotation";
import type { Spelled } from "../../wire/Spelled";
import type { Words } from "../../wire/Words";
import type { ImportItem } from "../../wire/ImportItem";
import type { MacroReview } from "../../wire/MacroReview";
import type { NotationRow } from "../../wire/NotationRow";
import type { Text } from "../../wire/Text";

/**
 * An entry with nothing in it, of a kind. A notation starts with the symbol of the
 * default language, which is the one every other language falls back on.
 */
export function emptyEntry(kind: EntryKind = "Notation", language = "en"): EntryEdit {
  return {
    kind,
    name: "",
    group: "",
    style: "",
    sort: "",
    keywords: [],
    arguments: 0,
    symbol: kind === "Notation" ? [{ language, latex: "", typst: "" }] : [],
    description: [],
    units: [],
    short: [],
    long: [],
  };
}

/** The text written for exactly `language`; empty when there is none. */
export function textIn(words: Words[], language: string): string {
  return words.find((one) => one.language === language)?.text ?? "";
}

/**
 * The words with the text of `language` set (an empty text takes the language out), the
 * other languages kept, in the order of `languages`.
 */
export function withText(words: Words[], language: string, text: string, languages: string[]): Words[] {
  const others = words.filter((one) => one.language !== language);
  const all = text.trim() === "" ? others : [...others, { language, text }];
  return languages.flatMap((one) => all.filter((entry) => entry.language === one));
}

/** The text a document in `language` prints, else the first there is: what a row shows of a field. */
export function firstText(words: Words[], language = ""): string {
  return textIn(words, language) || (words.find((one) => one.text !== "")?.text ?? "");
}

/** The symbol written for exactly `language`. */
export function spellingIn(symbol: Spelled[], language: string): Spelled | undefined {
  return symbol.find((one) => one.language === language);
}

/** Whether the symbol is written for several languages: the form then shows one box each. */
export function isPerLanguage(symbol: Spelled[]): boolean {
  return symbol.length > 1;
}

/**
 * The symbol with the spelling of `language` set. An empty spelling takes the language out,
 * except for the default language, which stays (empty) so that the form keeps its box.
 */
export function withSpelling(symbol: Spelled[], language: string, spelling: { latex: string; typst: string }, languages: string[]): Spelled[] {
  const others = symbol.filter((one) => one.language !== language);
  const empty = spelling.latex.trim() === "" && spelling.typst.trim() === "";
  const keep = !empty || language === languages[0];
  const all = keep ? [...others, { language, ...spelling }] : others;
  return languages.flatMap((one) => all.filter((entry) => entry.language === one));
}

/**
 * The symbol made the same in every language again: only the default language's spelling
 * stays, as the file writes `symbol = 'u'`.
 */
export function sameEverywhere(symbol: Spelled[], languages: string[]): Spelled[] {
  const first = spellingIn(symbol, languages[0] ?? "en") ?? symbol[0];
  return first ? [{ ...first, language: languages[0] ?? first.language }] : [];
}

/** Why a language code cannot be added, or `null` when it can. */
export type LanguageProblem = "empty" | "form" | "taken";

/** Whether `code` can be a new language: a code such as en, fr or pt-BR, not there yet; `latex` and `typst` name formats. */
export function languageProblem(code: string, languages: string[]): LanguageProblem | null {
  const trimmed = code.trim();
  if (trimmed === "") return "empty";
  if (!/^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$/.test(trimmed) || trimmed === "latex" || trimmed === "typst") return "form";
  return languages.includes(trimmed) ? "taken" : null;
}

/** The languages with `code` made the default (first); the others keep their order. */
export function withDefault(languages: string[], code: string): string[] {
  return languages.includes(code) ? [code, ...languages.filter((one) => one !== code)] : languages;
}

/** Why a name cannot be used, or `null` when it can. */
export type NameProblem = "empty" | "form" | "taken";

/**
 * Whether a name can be the name of an entry: two letters or more, with at most one
 * prefix of the same shape before a dot (`blq.thickness`). No digit: in LaTeX the name is a
 * command, and commands have none.
 */
export function nameProblem(name: string, taken: string[]): NameProblem | null {
  const trimmed = name.trim();
  if (trimmed === "") return "empty";
  const part = /^[A-Za-z]{2,}$/;
  const parts = trimmed.split(".");
  if (parts.length > 2 || !parts.every((one) => part.test(one))) return "form";
  return taken.includes(trimmed) ? "taken" : null;
}

/** Everything of an entry a search looks in. */
function haystack(entry: EntryEdit): string {
  const symbols = entry.symbol.flatMap((one) => [one.typst, one.latex]);
  const texts = [entry.description, entry.units, entry.short, entry.long].flatMap((words) => words.map((one) => one.text));
  return [entry.name, ...symbols, ...texts, entry.group, ...entry.keywords].join(" ");
}

/** The rows whose name, symbol, words or keywords have all the words of `query`. */
export function filterRows(rows: NotationRow[], query: string): NotationRow[] {
  return matching(rows, query, (row) => haystack(row.entry));
}

/** A section of the list: a group and the rows in it. */
export interface Section {
  /** The key of the group; empty for the rows in no group. */
  key: string;
  /** The title of the group, or its key when it has none. */
  title: string;
  /** How deep the group is: the dots of its key. */
  depth: number;
  rows: NotationRow[];
}

/** The rows in the order of the groups, then the rows in no group; a group without rows is left out. */
export function sectionsOf(rows: NotationRow[], groups: GroupRow[], language = ""): Section[] {
  const sections: Section[] = [];
  for (const group of groups) {
    const own = rows.filter((row) => row.entry.group === group.key);
    if (own.length > 0) sections.push({ key: group.key, title: firstText(group.title, language) || group.key, depth: group.key.split(".").length - 1, rows: own });
  }
  const known = new Set(groups.map((group) => group.key));
  const loose = rows.filter((row) => row.entry.group === "" || !known.has(row.entry.group));
  if (loose.length > 0) sections.push({ key: "", title: "", depth: 0, rows: loose });
  return sections;
}

/** The symbol a document in `language` prints: its own, else that of the default language, the first. */
function printed(symbol: Spelled[], language: string): Spelled | undefined {
  return spellingIn(symbol, language) ?? symbol[0];
}

/** What an entry is in `language`, as its row says it: the Typst of the symbol, or the short and long forms. */
export function symbolLine(entry: EntryEdit, language = ""): string {
  if (entry.kind === "Notation") return printed(entry.symbol, language)?.typst ?? "";
  const [short, long] = [firstText(entry.short, language), firstText(entry.long, language)];
  return long ? `${short} — ${long}` : short;
}

/** The letters put for the arguments of a notation where it is shown. */
const LETTERS = ["x", "y", "z", "u", "v", "w", "p", "q", "r"];

/** The symbol of a notation in `language` as it can be drawn: letters for its arguments; `null` without one. */
export function sampleOf(entry: Pick<EntryEdit, "symbol" | "arguments">, language = ""): Spelled | null {
  const symbol = printed(entry.symbol, language);
  if (!symbol || (symbol.typst.trim() === "" && symbol.latex.trim() === "")) return null;
  const filled = (form: string) => form.replace(/#(\d)/g, (_, rank: string) => LETTERS[Number(rank) - 1] ?? "x");
  return { language: symbol.language, typst: filled(symbol.typst), latex: filled(symbol.latex) };
}

/** The name as it is used in a formula: with placeholder arguments when it takes some. */
export function formulaUse(entry: EntryEdit): string {
  if (entry.kind !== "Notation" || entry.arguments === 0) return entry.name;
  return `${entry.name}(${LETTERS.slice(0, entry.arguments).join(", ")})`;
}

/** What is put in the text for an entry: a formula that uses it, or the acronym. */
export function insertionOf(entry: EntryEdit): Text[number] {
  if (entry.kind === "Notation") {
    return { kind: { type: "Math", value: { source: formulaUse(entry) } }, revision: null, comments: [] };
  }
  return { kind: { type: "Acronym", value: { key: entry.name, form: "Auto" } }, revision: null, comments: [] };
}

/** The names the rows have. */
export function namesOf(rows: NotationRow[]): string[] {
  return rows.map((row) => row.entry.name);
}

/** What the list marks on a row: never used. */
export function isUnused(row: NotationRow): boolean {
  return row.uses.length === 0;
}

/** The kinds that are an acronym or an abbreviation: they have a short and a long form. */
export function isWord(kind: EntryKind): boolean {
  return kind !== "Notation";
}

/**
 * Whether an entry has what it needs to be saved: a symbol, or a short form, in the default
 * language (`language`), which every other falls back on.
 */
export function complete(entry: EntryEdit, language: string): boolean {
  if (isWord(entry.kind)) return textIn(entry.short, language).trim() !== "";
  const symbol = spellingIn(entry.symbol, language);
  return symbol !== undefined && (symbol.typst.trim() !== "" || symbol.latex.trim() !== "");
}

/** Whether the review of a definition can be accepted: it can be added, or put in place of the old one. */
export function acceptable(review: MacroReview): boolean {
  return review.status === "New" || review.status === "Conflict";
}

/** The names a review takes at first: the new ones; a conflict is chosen by hand. */
export function takenAtFirst(reviews: MacroReview[]): string[] {
  return reviews.filter((review) => review.status === "New").map((review) => review.name);
}

/** The entries to import for the names chosen: each says whether it replaces an old one. */
export function itemsOf(reviews: MacroReview[], chosen: string[]): ImportItem[] {
  const items: ImportItem[] = [];
  for (const review of reviews) {
    if (!chosen.includes(review.name) || !acceptable(review) || review.entry === null) continue;
    items.push({ entry: review.entry, replace: review.status === "Conflict" });
  }
  return items;
}

/**
 * Where a move of an entry goes: the entry to put it before (`null` for the end of its list).
 * Entries move among those of the same kind, in the order of the file; `null` when it is
 * already first (up) or last (down).
 */
export function moveTarget(rows: NotationRow[], name: string, direction: "up" | "down"): { before: string | null } | null {
  const own = rows.find((row) => row.entry.name === name);
  if (!own) return null;
  const same = rows.filter((row) => row.entry.kind === own.entry.kind).map((row) => row.entry.name);
  const at = same.indexOf(name);
  if (direction === "up") return at <= 0 ? null : { before: same[at - 1] ?? null };
  if (at < 0 || at >= same.length - 1) return null;
  return { before: same[at + 2] ?? null };
}

/** The keywords typed as a line (`fluid, flow`) as a list. */
export function keywordsOf(line: string): string[] {
  return line.split(",").map((keyword) => keyword.trim()).filter((keyword) => keyword !== "");
}

/** The keywords of the document and the library together, each once: what a keyword box suggests. */
export function allKeywords(found: { rows: NotationRow[]; library_keywords: string[] } | null): string[] {
  const own = (found?.rows ?? []).flatMap((row) => row.entry.keywords);
  return [...new Set([...own, ...(found?.library_keywords ?? [])])].sort();
}

/** The groups of the document and, after them, those only the library has: what a group box offers. */
export function allGroups(own: GroupRow[], library: GroupRow[]): { group: GroupRow; fromLibrary: boolean }[] {
  const known = new Set(own.map((group) => group.key));
  return [
    ...own.map((group) => ({ group, fromLibrary: false })),
    ...library.filter((group) => !known.has(group.key)).map((group) => ({ group, fromLibrary: true })),
  ];
}

/** The entries of the library whose name, summary, words, group or keywords have all the words of `query`. */
export function filterLibrary(entries: LibraryNotation[], query: string): LibraryNotation[] {
  return matching(entries, query, (entry) => [entry.name, entry.summary, entry.description, entry.group, ...entry.keywords].join(" "));
}

/** A section of the library's list. */
export interface LibrarySection {
  key: string;
  title: string;
  depth: number;
  entries: LibraryNotation[];
}

/** The library's entries in the order of its groups, then those in no group. */
export function librarySections(entries: LibraryNotation[], groups: GroupRow[], language = ""): LibrarySection[] {
  const sections: LibrarySection[] = [];
  const known = new Set(groups.map((group) => group.key));
  for (const group of groups) {
    const own = entries.filter((entry) => entry.group === group.key);
    if (own.length > 0) sections.push({ key: group.key, title: firstText(group.title, language) || group.key, depth: group.key.split(".").length - 1, entries: own });
  }
  const loose = entries.filter((entry) => entry.group === "" || !known.has(entry.group));
  if (loose.length > 0) sections.push({ key: "", title: "", depth: 0, entries: loose });
  return sections;
}

/** The keywords of the notations listed, each with how many have it, the most used first. */
export function keywordCounts(rows: NotationRow[]): KeywordCount[] {
  return mergeKnown(rows.flatMap((row) => row.entry.keywords.map((keyword) => ({ keyword, count: 1 }))));
}

/** The rows that have all the keywords chosen. */
export function withKeywords(rows: NotationRow[], wanted: string[]): NotationRow[] {
  return rows.filter((row) => hasKeywords(row.entry, wanted));
}

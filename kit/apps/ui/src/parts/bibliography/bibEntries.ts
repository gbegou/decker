// The logic of the bibliography manager, without a window: what the form offers for each
// kind of entry, how the list is searched and sorted, and how an entry is made from what
// was typed. The panel (`Bibliography.svelte`) only draws it.

import type { Text } from "../../wire/Text";
import type { BibEntryRow } from "../../wire/BibEntryRow";
import type { BibEntryEdit } from "../../wire/BibEntryEdit";
import type { BibEntryField } from "../../wire/BibEntryField";
import type { ImportReport } from "../../wire/ImportReport";
import { known, say } from "../../words/words";
import { fold } from "./keywords";

/** A kind of entry, with the fields its form shows. The same list as `decker-science` (`TYPES`). */
export interface EntryType {
  name: string;
  /** The fields an entry of this kind must have. */
  required: string[];
  /** The fields it often has. */
  optional: string[];
}

export const ENTRY_TYPES: EntryType[] = [
  { name: "article", required: ["author", "title", "journal", "year"], optional: ["volume", "number", "pages", "month", "doi", "url"] },
  { name: "book", required: ["author", "title", "publisher", "year"], optional: ["editor", "volume", "series", "address", "edition", "isbn"] },
  { name: "inproceedings", required: ["author", "title", "booktitle", "year"], optional: ["editor", "pages", "publisher", "address", "doi"] },
  { name: "incollection", required: ["author", "title", "booktitle", "publisher", "year"], optional: ["editor", "pages", "chapter", "address"] },
  { name: "inbook", required: ["author", "title", "chapter", "publisher", "year"], optional: ["editor", "pages", "volume", "address"] },
  { name: "phdthesis", required: ["author", "title", "school", "year"], optional: ["address", "month", "url"] },
  { name: "mastersthesis", required: ["author", "title", "school", "year"], optional: ["address", "month", "url"] },
  { name: "techreport", required: ["author", "title", "institution", "year"], optional: ["number", "address", "month", "url"] },
  { name: "proceedings", required: ["title", "year"], optional: ["editor", "publisher", "address", "volume", "series"] },
  { name: "unpublished", required: ["author", "title", "note"], optional: ["year", "month", "url"] },
  { name: "online", required: ["title", "url"], optional: ["author", "year", "urldate", "note"] },
  { name: "misc", required: [], optional: ["author", "title", "howpublished", "year", "month", "note", "url"] },
];

/** The fields the form shows for a kind, required first. */
export function formFields(kind: string): string[] {
  const type = ENTRY_TYPES.find((one) => one.name === kind);
  return type ? [...type.required, ...type.optional] : ["author", "title", "year"];
}

/** Whether a field of a kind must be filled. */
export function isRequired(kind: string, field: string): boolean {
  return ENTRY_TYPES.find((one) => one.name === kind)?.required.includes(field) ?? false;
}

/** How the list can be ordered. */
export type SortBy = "author" | "year" | "title" | "key" | "uses";

/** The authors as a line: "Knuth", "Knuth and Lamport", "Knuth et al.". */
export function authorsLine(entry: Pick<Listed, "authors">, and = "and", etAl = "et al."): string {
  const names = entry.authors;
  if (names.length <= 2) return names.join(` ${and} `);
  return `${names[0]} ${etAl}`;
}

/**
 * What the list needs of an entry, so that the entries of the document and the summaries of the
 * library are searched, filtered and sorted by the same code.
 */
export interface Listed {
  key: string;
  kind: string;
  authors: string[];
  year: string;
  title: string;
  keywords: string[];
  container?: string;
  fields?: BibEntryField[];
  uses?: unknown[];
  /** The person's own notes about it. */
  summary?: string;
}

/** The places a word of a search can be looked for in: `author:roe`, `year:2001`. */
const PLACES: Record<string, (entry: Listed) => string> = {
  author: (entry) => [...entry.authors, ...fieldsNamed(entry, "author", "editor")].join(" "),
  year: (entry) => entry.year,
  type: (entry) => entry.kind,
  keyword: (entry) => entry.keywords.join(" "),
  key: (entry) => entry.key,
  title: (entry) => entry.title,
};

/** The values of some fields of an entry. */
function fieldsNamed(entry: Listed, ...names: string[]): string[] {
  return (entry.fields ?? []).filter((field) => names.includes(field.name)).map((field) => field.value);
}

/** Everything of an entry a search looks in: keywords, the summary and every field too. */
function haystack(entry: Listed): string {
  const values = (entry.fields ?? []).map((field) => field.value);
  const own = [entry.key, entry.kind, ...entry.authors, entry.year, entry.title, entry.container ?? "", ...entry.keywords];
  return fold([...own, ...values, entry.summary ?? ""].join(" "));
}

/**
 * The entries every word of `query` is found in (capitals and accents do not count); all when it
 * is empty. A word may say where to look: `author:roe`.
 */
export function filterBibEntries<T extends Listed>(entries: T[], query: string): T[] {
  const words = fold(query).split(/\s+/).filter((word) => word !== "");
  if (words.length === 0) return entries;
  return entries.filter((entry) => {
    const text = haystack(entry);
    return words.every((word) => {
      const at = word.indexOf(":");
      const place = at > 0 ? PLACES[word.slice(0, at)] : undefined;
      return place ? fold(place(entry)).includes(word.slice(at + 1)) : text.includes(word);
    });
  });
}

/** The works in the order asked; a new list, the file order is kept for equal ones. */
export function sortBibEntries<T extends Listed>(entries: T[], by: SortBy): T[] {
  const text = (a: string, b: string): number => a.localeCompare(b, undefined, { sensitivity: "base" });
  const compare: Record<SortBy, (a: T, b: T) => number> = {
    author: (a, b) => text(a.authors[0] ?? "", b.authors[0] ?? "") || text(a.year, b.year),
    year: (a, b) => text(a.year, b.year),
    title: (a, b) => text(a.title, b.title),
    key: (a, b) => text(a.key, b.key),
    uses: (a, b) => (b.uses?.length ?? 0) - (a.uses?.length ?? 0),
  };
  return [...entries].sort(compare[by]);
}

/** An entry's form with nothing in it, for a kind. */
export function emptyBibEntry(kind = "article"): BibEntryEdit {
  return { kind, key: "", fields: [] };
}

/** The form of an entry that is in the file: what it has, to be changed. */
export function editOf(entry: BibEntryRow): BibEntryEdit {
  return { kind: entry.kind, key: entry.key, fields: entry.fields.map((field) => ({ ...field })) };
}

/** The value of a field of a form; empty when it has none. */
export function valueOf(edit: BibEntryEdit, name: string): string {
  return edit.fields.find((field) => field.name === name)?.value ?? "";
}

/** A form with a field set (added at the end when it was not there). A year typed in digits is written as a number, as BibTeX files do. */
export function withField(edit: BibEntryEdit, name: string, value: string): BibEntryEdit {
  const raw = name === "year" && /^\d{1,4}$/.test(value.trim());
  const field: BibEntryField = { name, value: raw ? value.trim() : value, raw };
  const has = edit.fields.some((one) => one.name === name);
  const fields = has ? edit.fields.map((one) => (one.name === name ? { ...one, ...field } : one)) : [...edit.fields, field];
  return { ...edit, fields };
}

/** A form of another kind: the fields stay, since a field that is not in the new kind may still be wanted. */
export function withKind(edit: BibEntryEdit, kind: string): BibEntryEdit {
  return { ...edit, kind };
}

/** The first family name of an author field: "Knuth, Donald" and "Donald Knuth" both give "Knuth". */
export function familyName(authors: string): string {
  const first = authors.split(/\s+and\s+/)[0]?.trim() ?? "";
  const family = first.includes(",") ? (first.split(",")[0] ?? "") : (first.split(/\s+/).pop() ?? "");
  return family.normalize("NFD").replace(/[^A-Za-z0-9]/g, "");
}

/** A key from the first author and the year (`knuth1984`), a letter added until it is free. */
export function suggestKey(edit: BibEntryEdit, taken: string[]): string {
  const year = valueOf(edit, "year").replace(/\D/g, "").slice(0, 4);
  const base = (familyName(valueOf(edit, "author") || valueOf(edit, "editor")).toLowerCase() + year) || "entry";
  if (!taken.includes(base)) return base;
  const letter = [..."abcdefghijklmnopqrstuvwxyz"].find((one) => !taken.includes(base + one));
  return letter ? base + letter : `${base}-new`;
}

/** Whether a key can be used: not empty, no space, comma, brace, quote… */
export function isUsableKey(key: string): boolean {
  return key !== "" && !/[\s,{}()"#%'=~\\]/.test(key);
}

/** The fields a form still lacks for its kind: those required and empty. */
export function lacking(edit: BibEntryEdit): string[] {
  const type = ENTRY_TYPES.find((one) => one.name === edit.kind);
  const has = (name: string): boolean => valueOf(edit, name).trim() !== "";
  return (type?.required ?? []).filter((name) => !has(name) && !(name === "author" && has("editor")));
}

/** The citation of an entry (or of several, in one bracket), as the document puts it in a line. */
export function citationOf(key: string | string[]): Text[number] {
  const items = (Array.isArray(key) ? key : [key]).map((one) => ({ key: one, prefix: "", locator: "" }));
  return { kind: { type: "Citation", value: { items, form: "Parenthetical" } }, revision: null, comments: [] };
}

/** What the list marks on an entry: never cited, and what it lacks. */
export interface Marks {
  uncited: boolean;
  missing: string[];
}

/** The marks of an entry. */
export function marksOf(entry: BibEntryRow): Marks {
  return { uncited: entry.uses.length === 0, missing: entry.missing };
}

/** The name of a field as the form shows it; a field without words shows its own name. */
export function fieldLabel(name: string): string {
  const id = `bibliography.field.${name}`;
  return known(id) ? say(id) : name;
}

/** The name of a kind of work as the form shows it. */
export function kindLabel(kind: string): string {
  const id = `bibliography.kind.${kind}`;
  return known(id) ? say(id) : kind;
}

/** What an import did, in one line, without what did not happen: "4 added, 1 already present". */
export function importLine(report: ImportReport): string {
  const { added, duplicates, renamed } = report;
  const parts = [
    added.length > 0 || duplicates.length === 0 ? say("bibliography.reportAdded", { count: added.length }) : "",
    duplicates.length > 0 ? say("bibliography.reportSkipped", { count: duplicates.length }) : "",
    renamed.length > 0 ? say("bibliography.reportRenamed", { count: renamed.length }) : "",
  ];
  return parts.filter((part) => part !== "").join(", ");
}

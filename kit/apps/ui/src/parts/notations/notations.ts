// The logic of the notation manager, without a window: how the list is searched and
// grouped, what a name may be, what is put in the text for an entry, and which lines of a
// preamble review are taken. The panel (`Notations.svelte`) only draws it.

import type { EntryEdit } from "../../wire/EntryEdit";
import type { EntryKind } from "../../wire/EntryKind";
import type { GroupRow } from "../../wire/GroupRow";
import type { ImportItem } from "../../wire/ImportItem";
import type { MacroReview } from "../../wire/MacroReview";
import type { NotationRow } from "../../wire/NotationRow";
import type { Text } from "../../wire/Text";

/** An entry with nothing in it, of a kind. */
export function emptyEntry(kind: EntryKind = "Notation"): EntryEdit {
  return {
    kind,
    name: "",
    group: "",
    style: "",
    sort: "",
    tags: [],
    arguments: 0,
    latex: "",
    typst: "",
    description: "",
    units: "",
    short: "",
    long: "",
  };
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

/** Everything of an entry a search looks in, in lower case. */
function haystack(entry: EntryEdit): string {
  const parts = [entry.name, entry.typst, entry.latex, entry.description, entry.short, entry.long, entry.group, ...entry.tags];
  return parts.join(" ").toLowerCase();
}

/** The rows whose name, symbol, words or tags have all the words of `query`. */
export function filterRows(rows: NotationRow[], query: string): NotationRow[] {
  const words = query.toLowerCase().split(/\s+/).filter((word) => word !== "");
  if (words.length === 0) return rows;
  return rows.filter((row) => {
    const text = haystack(row.entry);
    return words.every((word) => text.includes(word));
  });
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
export function sectionsOf(rows: NotationRow[], groups: GroupRow[]): Section[] {
  const sections: Section[] = [];
  for (const group of groups) {
    const own = rows.filter((row) => row.entry.group === group.key);
    if (own.length > 0) sections.push({ key: group.key, title: group.title || group.key, depth: group.key.split(".").length - 1, rows: own });
  }
  const known = new Set(groups.map((group) => group.key));
  const loose = rows.filter((row) => row.entry.group === "" || !known.has(row.entry.group));
  if (loose.length > 0) sections.push({ key: "", title: "", depth: 0, rows: loose });
  return sections;
}

/** What the symbol of an entry is, as the row shows it: the Typst, else the long form. */
export function symbolLine(entry: EntryEdit): string {
  if (entry.kind === "Notation") return entry.typst;
  return entry.long ? `${entry.short} — ${entry.long}` : entry.short;
}

/** The name as it is used in a formula: with placeholder arguments when it takes some. */
export function formulaUse(entry: EntryEdit): string {
  if (entry.kind !== "Notation" || entry.arguments === 0) return entry.name;
  const letters = ["x", "y", "z", "u", "v", "w", "p", "q", "r"];
  return `${entry.name}(${letters.slice(0, entry.arguments).join(", ")})`;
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

/** Whether an entry has what it needs to be saved: a symbol, or a short form. */
export function complete(entry: EntryEdit): boolean {
  return isWord(entry.kind) ? entry.short.trim() !== "" : entry.typst.trim() !== "" || entry.latex.trim() !== "";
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

/** The tags typed as a line (`fluid, flow`) as a list. */
export function tagsOf(line: string): string[] {
  return line.split(",").map((tag) => tag.trim()).filter((tag) => tag !== "");
}

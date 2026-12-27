// What is offered for an entry of the bibliography, value by value, for the person to take or
// leave: a record found for its identifier, the proposal of an assistant, the values of its
// copies when several entries are made one. The window shows it beside the entry (FieldReview).

import { compared, mergedFields, takenOf, type Comparison } from "$ui/library/browse";
import type { OpenLibrary, TakenEntry } from "$ui/library/open.svelte";
import type { LibraryProposal } from "$ui/wire/LibraryProposal";
import type { BibEntryRow } from "$ui/wire/BibEntryRow";
import type { BibEntryEdit } from "$ui/wire/BibEntryEdit";
import { say } from "$ui/words/words";

/** Values offered for an entry, to be taken one by one. */
export interface Offer {
  title: string;
  /** Who offers, when it is an assistant. */
  by?: string;
  why: string;
  /** The entry there is; `null` for a new one. */
  old: string | null;
  rows: Comparison[];
  kind: { now: string; value: string } | null;
  /** The key that is offered, when it is another one. */
  key?: Comparison | null;
  apply: string;
  /** Takes what was chosen; gives the entry written. */
  take: (rows: Comparison[], kind: string | null, key: string | null) => Promise<TakenEntry>;
  /** The keys that taking it changes, `key` being the one chosen: each with what it becomes. */
  changes?: (key: string | null) => [string, string][];
  /** What leaving it means, for a proposal: it is answered with a no. */
  leave?: () => Promise<void>;
}

/** A record found for an identifier, beside the entry of key `old`, or as a new entry. */
export function recordOffer(library: OpenLibrary, all: BibEntryRow[], record: BibEntryEdit, old: string | null): Offer {
  const now = all.find((entry) => entry.key === old) ?? null;
  return {
    title: say("manager.compare.lookUp"),
    why: "",
    old,
    rows: compared(now?.fields ?? [], record.fields),
    kind: now && now.kind === record.kind ? null : { now: now?.kind ?? "", value: record.kind },
    apply: say(old === null ? "manager.compare.create" : "manager.compare.apply"),
    take: (rows, kind) => library.takeFields(old, kind, null, takenOf(rows)),
  };
}

/** What an assistant proposes for an entry, or as a new one; `null` when it proposes something else. */
export function proposalOffer(library: OpenLibrary, all: BibEntryRow[], proposal: LibraryProposal): Offer | null {
  if (proposal.what.type !== "Entry") return null;
  const { key, new_key, kind, fields } = proposal.what.value;
  const now = all.find((entry) => entry.key === key) ?? null;
  // A new entry takes the key unless the person says no; one that is there keeps its own unless they say yes.
  const offered = new_key && new_key !== key ? { name: "key", now: key ?? "", value: new_key, take: key === null } : null;
  return {
    title: key === null ? say("manager.compare.new") : say("manager.compare.change", { key }),
    by: proposal.by,
    why: proposal.why,
    old: key,
    rows: fields.map((field) => ({ ...field, take: field.now.trim() === "" })),
    kind: kind && kind !== now?.kind ? { now: now?.kind ?? "", value: kind } : null,
    key: offered,
    apply: say(key === null ? "manager.compare.create" : "manager.compare.apply"),
    take: (rows, taken, chosen) => library.answer(proposal.id, { type: "Fields", value: { key: chosen, kind: taken, fields: takenOf(rows) } }),
    changes: (chosen) => (key && chosen && chosen !== key ? [[key, chosen]] : []),
    leave: async () => void (await library.answer(proposal.id, { type: "Dismiss" })),
  };
}

/** One entry made of several: the first stays, with what is taken of the others; `null` when there is nothing to merge. */
export function mergeOffer(library: OpenLibrary, entries: BibEntryRow[]): Offer | null {
  const [into, ...others] = entries;
  if (!into || others.length === 0) return null;
  return {
    title: say("manager.compare.merge", { key: into.key }),
    why: "",
    old: into.key,
    rows: compared(into.fields, mergedFields(into, others)).map((row) => (row.name === "file" ? { ...row, take: true } : row)),
    kind: null,
    apply: say("manager.mergeTitle"),
    take: async (rows) => {
      const taken = takenOf(rows);
      const names = new Set(taken.map((field) => field.name));
      const fields = [...into.fields.filter((field) => !names.has(field.name)), ...taken];
      const entry = { kind: into.kind, key: into.key, fields };
      await library.changeBibEntries({ type: "Merge", value: { into: into.key, from: others.map((other) => other.key), entry } });
      return { key: into.key, taken: null };
    },
    changes: () => others.map((other) => [other.key, into.key]),
  };
}

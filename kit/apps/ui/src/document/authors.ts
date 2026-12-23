// The institutions of the authors, as the panel of the document writes them.
//
// The document keeps each institution once, in a list, and each author the ranks of theirs
// (wire/Metadata.ts): two authors of one laboratory share one line of the title block. In
// the panel each author has a field with the names, a semicolon between two, since the name
// of an institution often holds commas ("Dept of Physics, Brest").

import type { Metadata } from "../wire/Metadata";

/** The institutions of an author, as one line. */
export function institutionsOf(meta: Metadata, rank: number): string {
  const own = meta.authors[rank]?.affiliations ?? [];
  return own.flatMap((at) => meta.affiliations[at] ?? []).join("; ");
}

/**
 * Gives an author the institutions typed. One that is known is shared, a new one is added,
 * and one that no author has any more is taken out. `meta` is changed.
 */
export function setInstitutions(meta: Metadata, rank: number, typed: string): void {
  const names = typed
    .split(";")
    .map((name) => name.trim())
    .filter((name) => name !== "");
  const all = [...meta.affiliations];
  const ranks = meta.authors.map((author, at) => {
    if (at !== rank) return author.affiliations;
    return [...new Set(names)].map((name) => (all.includes(name) ? all.indexOf(name) : all.push(name) - 1));
  });
  const used = all.map((_, at) => at).filter((at) => ranks.some((own) => own.includes(at)));
  meta.affiliations = used.map((at) => all[at]!);
  meta.authors.forEach((author, at) => {
    author.affiliations = ranks[at]!.map((old) => used.indexOf(old)).filter((now) => now >= 0);
  });
}

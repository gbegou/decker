import { describe, expect, it } from "vitest";
import type { BibEntryRow } from "../../wire/BibEntryRow";
import {
  authorsLine,
  citationOf,
  editOf,
  emptyBibEntry,
  filterBibEntries,
  formFields,
  importLine,
  isUsableKey,
  lacking,
  marksOf,
  sortBibEntries,
  suggestKey,
  withField,
} from "./bibEntries";

/** A work with what a test cares about. */
function entry(key: string, authors: string[], year: string, title: string, uses = 0): BibEntryRow {
  const at = { block: 1, part: { type: "Body" as const }, offset: 0 };
  return {
    file: "r.bib",
    key,
    kind: "book",
    authors,
    year,
    title,
    container: "Press",
    keywords: [],
    in_library: null,
    differs: false,
    fields: [{ name: "title", value: title, raw: false }],
    missing: [],
    summary: "",
    attached: [],
    uses: Array.from({ length: uses }, () => ({ key, at, context: key })),
  };
}

const ENTRIES: BibEntryRow[] = [
  entry("lamport1986", ["Lamport"], "1986", "LaTeX", 2),
  entry("knuth1984", ["Knuth"], "1984", "The TeXbook"),
  entry("abel1990", ["Abel", "Baker", "Chen"], "1990", "Deep water"),
];
const [LAMPORT, KNUTH, ABEL] = ENTRIES as [BibEntryRow, BibEntryRow, BibEntryRow];

describe("the list", () => {
  it("is searched word by word, in every field, capitals not counting", () => {
    expect(filterBibEntries(ENTRIES, "tex knuth").map((one) => one.key)).toEqual(["knuth1984"]);
    expect(filterBibEntries(ENTRIES, "PRESS").length).toBe(3);
    expect(filterBibEntries(ENTRIES, "  ")).toBe(ENTRIES);
    expect(filterBibEntries(ENTRIES, "nothing like it")).toEqual([]);
    expect(filterBibEntries(ENTRIES, "author:KNÙTH year:19").map((one) => one.key)).toEqual(["knuth1984"]);
    expect(filterBibEntries(ENTRIES, "title:knuth")).toEqual([]);
  });

  it("is sorted by author, year, title, key or number of uses, without changing the list it was given", () => {
    const keys = (by: Parameters<typeof sortBibEntries>[1]): string[] => sortBibEntries(ENTRIES, by).map((one) => one.key);
    expect(keys("author")).toEqual(["abel1990", "knuth1984", "lamport1986"]);
    expect(keys("year")).toEqual(["knuth1984", "lamport1986", "abel1990"]);
    expect(keys("title")).toEqual(["abel1990", "lamport1986", "knuth1984"]);
    expect(keys("key")).toEqual(["abel1990", "knuth1984", "lamport1986"]);
    expect(keys("uses")[0]).toBe("lamport1986");
    expect(LAMPORT.key).toBe("lamport1986");
  });

  it("names the authors in a line", () => {
    expect(authorsLine(LAMPORT)).toBe("Lamport");
    expect(authorsLine({ authors: ["A", "B"] })).toBe("A and B");
    expect(authorsLine(ABEL)).toBe("Abel et al.");
    expect(authorsLine({ authors: [] })).toBe("");
  });

  it("marks what is never cited and what is missing", () => {
    expect(marksOf(LAMPORT).uncited).toBe(false);
    expect(marksOf(KNUTH).uncited).toBe(true);
    expect(marksOf({ ...KNUTH, missing: ["year"] }).missing).toEqual(["year"]);
  });
});

describe("the form", () => {
  it("shows the fields of the kind, the required ones first", () => {
    expect(formFields("article").slice(0, 4)).toEqual(["author", "title", "journal", "year"]);
    expect(formFields("patent")).toEqual(["author", "title", "year"]);
  });

  it("sets a field, adding it when it was not there, and writes a year as a number", () => {
    let edit = emptyBibEntry("book");
    edit = withField(edit, "author", "Knuth, Donald");
    edit = withField(edit, "year", "1984");
    edit = withField(edit, "author", "Knuth, D.");
    expect(edit.fields).toEqual([
      { name: "author", value: "Knuth, D.", raw: false },
      { name: "year", value: "1984", raw: true },
    ]);
    expect(withField(edit, "year", "in press").fields[1]).toEqual({ name: "year", value: "in press", raw: false });
  });

  it("suggests a key from the first author and the year, with a letter when it is taken", () => {
    let edit = withField(emptyBibEntry("book"), "author", "Donald E. Knuth and Leslie Lamport");
    edit = withField(edit, "year", "1984");
    expect(suggestKey(edit, [])).toBe("knuth1984");
    expect(suggestKey(edit, ["knuth1984"])).toBe("knuth1984a");
    expect(suggestKey(withField(emptyBibEntry(), "author", "Müller, Karl"), [])).toBe("muller");
    expect(suggestKey(emptyBibEntry(), [])).toBe("entry");
  });

  it("says which required fields are still empty, an editor standing for an author", () => {
    expect(lacking(emptyBibEntry("book"))).toEqual(["author", "title", "publisher", "year"]);
    const edited = withField(withField(emptyBibEntry("proceedings"), "title", "T"), "year", "2001");
    expect(lacking(edited)).toEqual([]);
    expect(lacking(withField(emptyBibEntry("book"), "editor", "E"))).toEqual(["title", "publisher", "year"]);
  });

  it("makes a copy to edit that does not touch the entry", () => {
    const edit = editOf(LAMPORT);
    edit.fields[0] = { name: "title", value: "changed", raw: false };
    expect(LAMPORT.fields[0]?.value).toBe("LaTeX");
  });

  it("accepts keys BibTeX can read", () => {
    expect(isUsableKey("knuth:1984-a")).toBe(true);
    for (const bad of ["", "a b", "a,b", "a{b", 'a"b']) expect(isUsableKey(bad)).toBe(false);
  });

  it("cites an entry in the form of a citation inline", () => {
    const inline = citationOf("knuth1984");
    expect(inline.kind).toEqual({
      type: "Citation",
      value: { items: [{ key: "knuth1984", prefix: "", locator: "" }], form: "Parenthetical" },
    });
  });
});

describe("what an import did", () => {
  const same = { key: "Gill1982", of: "Gill1982", reason: "Key" as const };
  it("says what happened, and not what did not", () => {
    expect(importLine({ added: ["a", "b"], renamed: [], duplicates: [] })).toBe("2 added");
    expect(importLine({ added: [], renamed: [], duplicates: [same] })).toBe("1 already present");
    expect(importLine({ added: ["a"], renamed: [["b", "a"]], duplicates: [same] })).toBe("1 added, 1 already present, 1 with a new key");
  });
});

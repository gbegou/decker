import { describe, expect, it } from "vitest";
import type { Work } from "../../wire/Work";
import {
  authorsLine,
  citationOf,
  editOf,
  emptyWork,
  filterWorks,
  formFields,
  isUsableKey,
  lacking,
  marksOf,
  sortWorks,
  suggestKey,
  withField,
} from "./works";

/** A work with what a test cares about. */
function work(key: string, authors: string[], year: string, title: string, uses = 0): Work {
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

const WORKS: Work[] = [
  work("lamport1986", ["Lamport"], "1986", "LaTeX", 2),
  work("knuth1984", ["Knuth"], "1984", "The TeXbook"),
  work("abel1990", ["Abel", "Baker", "Chen"], "1990", "Deep water"),
];
const [LAMPORT, KNUTH, ABEL] = WORKS as [Work, Work, Work];

describe("the list", () => {
  it("is searched word by word, in every field, capitals not counting", () => {
    expect(filterWorks(WORKS, "tex knuth").map((one) => one.key)).toEqual(["knuth1984"]);
    expect(filterWorks(WORKS, "PRESS").length).toBe(3);
    expect(filterWorks(WORKS, "  ")).toBe(WORKS);
    expect(filterWorks(WORKS, "nothing like it")).toEqual([]);
    expect(filterWorks(WORKS, "author:KNÙTH year:19").map((one) => one.key)).toEqual(["knuth1984"]);
    expect(filterWorks(WORKS, "title:knuth")).toEqual([]);
  });

  it("is sorted by author, year, title, key or number of uses, without changing the list it was given", () => {
    const keys = (by: Parameters<typeof sortWorks>[1]): string[] => sortWorks(WORKS, by).map((one) => one.key);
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
    let edit = emptyWork("book");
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
    let edit = withField(emptyWork("book"), "author", "Donald E. Knuth and Leslie Lamport");
    edit = withField(edit, "year", "1984");
    expect(suggestKey(edit, [])).toBe("knuth1984");
    expect(suggestKey(edit, ["knuth1984"])).toBe("knuth1984a");
    expect(suggestKey(withField(emptyWork(), "author", "Müller, Karl"), [])).toBe("muller");
    expect(suggestKey(emptyWork(), [])).toBe("entry");
  });

  it("says which required fields are still empty, an editor standing for an author", () => {
    expect(lacking(emptyWork("book"))).toEqual(["author", "title", "publisher", "year"]);
    const edited = withField(withField(emptyWork("proceedings"), "title", "T"), "year", "2001");
    expect(lacking(edited)).toEqual([]);
    expect(lacking(withField(emptyWork("book"), "editor", "E"))).toEqual(["title", "publisher", "year"]);
  });

  it("makes a copy to edit that does not touch the work", () => {
    const edit = editOf(LAMPORT);
    edit.fields[0] = { name: "title", value: "changed", raw: false };
    expect(LAMPORT.fields[0]?.value).toBe("LaTeX");
  });

  it("accepts keys BibTeX can read", () => {
    expect(isUsableKey("knuth:1984-a")).toBe(true);
    for (const bad of ["", "a b", "a,b", "a{b", 'a"b']) expect(isUsableKey(bad)).toBe(false);
  });

  it("cites a work in the form of a citation inline", () => {
    const inline = citationOf("knuth1984");
    expect(inline.kind).toEqual({
      type: "Citation",
      value: { items: [{ key: "knuth1984", prefix: "", locator: "" }], form: "Parenthetical" },
    });
  });
});

import { describe, expect, it } from "vitest";
import type { BibEntryRow } from "../wire/BibEntryRow";
import type { BibEntries } from "../wire/BibEntries";
import { clicked, compared, drawn, identifierIn, isSame, kindsOf, mergedFields, moved, NOTHING, only, reduced, takenOf } from "./browse";

/** An entry with what a test needs of it. */
function entry(key: string, more: Partial<BibEntryRow> = {}): BibEntryRow {
  const none = { file: "a.bib", kind: "article", authors: [], year: "", title: "", container: "", keywords: [], in_library: null, differs: false };
  return { ...none, key, fields: [], missing: [], uses: [], summary: "", attached: [], ...more };
}

describe("the filters", () => {
  const entries: BibEntries = {
    files: [],
    entries: [entry("a", { missing: ["year"], attached: ["data.csv"] }), entry("b", { kind: "book", attached: ["b.pdf"] }), entry("c", { attached: ["c.pdf"], summary: "S", keywords: ["tides"] })],
    uncited: [],
    unknown: [],
    keywords: [],
    similar: [],
    separator: ", ",
    duplicates: [["c", "a"]],
    unread: [],
  };
  it("reduce the list", () => {
    const keys = (filter: Parameters<typeof reduced>[1]): string[] => reduced(entries, filter).map((one) => one.key);
    expect(keys({ type: "all" })).toEqual(["a", "b", "c"]);
    expect(keys({ type: "incomplete" })).toEqual(["a"]);
    expect(keys({ type: "unread" })).toEqual(["b"]);
    expect(keys({ type: "duplicates" })).toEqual(["a", "c"]);
    expect(keys({ type: "kind", value: "book" })).toEqual(["b"]);
    expect(keys({ type: "keyword", value: "tides" })).toEqual(["c"]);
    expect(keys({ type: "cited", place: "/d", name: "d", keys: ["c", "x"] })).toEqual(["c"]);
  });
  it("are told apart, and the types counted", () => {
    expect(isSame({ type: "kind", value: "a" }, { type: "keyword", value: "a" })).toBe(false);
    expect(isSame({ type: "all" }, { type: "all" })).toBe(true);
    expect(kindsOf(entries.entries)).toEqual([["article", 2], ["book", 1]]);
  });
});

describe("choosing entries", () => {
  const listed = ["a", "b", "c", "d"];
  it("follows the pointer", () => {
    expect(clicked(NOTHING, listed, "b", { extend: false, add: false })).toEqual(only("b"));
    expect(clicked(only("b"), listed, "d", { extend: true, add: false }).keys).toEqual(["b", "c", "d"]);
    expect(clicked(only("b"), listed, "d", { extend: false, add: true }).keys).toEqual(["b", "d"]);
    expect(clicked(only("b"), listed, "b", { extend: false, add: true }).keys).toEqual([]);
  });
  it("follows the keys, and stays in the list", () => {
    expect(moved(NOTHING, listed, "ArrowDown", false)?.at).toBe("a");
    expect(moved(only("d"), listed, "ArrowDown", false)?.at).toBe("d");
    expect(moved(only("a"), listed, "End", true)?.keys).toEqual(listed);
    expect(moved(only("d"), listed, "PageUp", false)?.at).toBe("a");
    expect(moved(only("a"), listed, "x", false)).toBeNull();
    expect(moved(NOTHING, [], "ArrowDown", false)).toBeNull();
    // Cards, two side by side.
    expect(moved(only("a"), listed, "ArrowDown", false, 2)?.at).toBe("c");
    expect(moved(only("a"), listed, "ArrowRight", false, 2)?.at).toBe("b");
    expect(moved(only("b"), listed, "ArrowUp", false, 2)?.at).toBe("b");
    expect(moved(only("a"), listed, "ArrowRight", false)).toBeNull();
  });
  it("draws what is in view", () => {
    expect(drawn(1000, 50, 5000, 500)).toEqual({ start: 92, end: 118 });
    expect(drawn(3, 50, 0, 500)).toEqual({ start: 0, end: 3 });
  });
});

describe("comparing fields", () => {
  it("takes what is missing and asks for the rest", () => {
    const now = [{ name: "title", value: "{Tides}", raw: false }, { name: "volume", value: "1", raw: false }];
    const rows = compared(now, [{ name: "title", value: "Tides" }, { name: "volume", value: "2" }, { name: "year", value: "2001" }, { name: "note", value: " " }]);
    expect(rows).toEqual([
      { name: "volume", now: "1", value: "2", take: false },
      { name: "year", now: "", value: "2001", take: true },
    ]);
    expect(takenOf(rows)).toEqual([{ name: "year", value: "2001", raw: true }]);
  });
  it("merges records, whose files add up", () => {
    const field = (name: string, value: string) => ({ name, value, raw: false });
    const into = entry("a", { fields: [field("title", "T"), field("file", "a.pdf")] });
    const other = entry("b", { fields: [field("title", "U"), field("doi", "10.1/x"), field("file", "b.pdf")] });
    expect(mergedFields(into, [other])).toEqual([
      { name: "title", value: "U" },
      { name: "doi", value: "10.1/x" },
      { name: "file", value: "a.pdf;b.pdf" },
    ]);
  });
});

describe("an identifier that is pasted", () => {
  it("is known", () => {
    expect(identifierIn(" https://doi.org/10.5555/abc.1 ")).toBe("10.5555/abc.1");
    expect(identifierIn("doi: 10.5555/x")).toBe("10.5555/x");
    expect(identifierIn("arXiv:2101.00001v2")).toBe("2101.00001v2");
    expect(identifierIn("2101.00001")).toBe("2101.00001");
  });
  it("is not looked for in a text", () => {
    expect(identifierIn("@article{a, doi = {10.5555/x}}")).toBeNull();
    expect(identifierIn("tides")).toBeNull();
  });
});

import { describe, expect, it } from "vitest";
import {
  byKeywords,
  fold,
  joinKeywords,
  mergeKnown,
  separatorOf,
  spellingFor,
  suggest,
  toggled,
  withKeyword,
} from "./keywords";

const KNOWN = [
  { keyword: "Écoulement", count: 4 },
  { keyword: "boundary layer", count: 3 },
  { keyword: "Flow", count: 2 },
];

describe("suggestions", () => {
  it("ignore case and accents, put the words that start with the text first, and skip the chosen ones", () => {
    expect(fold("Écoulement")).toBe("ecoulement");
    expect(suggest("ecoul", KNOWN, [])).toEqual(["Écoulement"]);
    expect(suggest("LAY", KNOWN, [])).toEqual(["boundary layer"]);
    expect(suggest("o", KNOWN, [])).toEqual(["Écoulement", "boundary layer", "Flow"]);
    expect(suggest("fl", KNOWN, [])).toEqual(["Flow"]);
    expect(suggest("flow", KNOWN, ["FLOW"])).toEqual([]);
    expect(suggest("  ", KNOWN, [])).toEqual([]);
  });

  it("make the spelling already in use win over a new variant", () => {
    expect(spellingFor("flow", KNOWN)).toBe("Flow");
    expect(spellingFor(" turbulence ", KNOWN)).toBe("turbulence");
    expect(withKeyword(["Flow"], "flow")).toEqual(["Flow"]);
    expect(withKeyword(["Flow"], "heat")).toEqual(["Flow", "heat"]);
  });

  it("merge the keywords of the document and of the library", () => {
    const merged = mergeKnown(KNOWN, [{ keyword: "Flow", count: 10 }, { keyword: "heat", count: 1 }]);
    expect(merged.map((row) => `${row.keyword}:${row.count}`)).toEqual(["Flow:12", "Écoulement:4", "boundary layer:3", "heat:1"]);
  });
});

describe("the field and the filter", () => {
  it("keeps the separator of the file", () => {
    expect(separatorOf("a; b")).toBe("; ");
    expect(separatorOf("a,b")).toBe(",");
    expect(separatorOf("a")).toBeNull();
    expect(joinKeywords(["a", "b"], "; ")).toBe("a; b");
  });

  it("keeps the entries that have every keyword chosen", () => {
    const entries = [{ keywords: ["Flow", "heat"] }, { keywords: ["flow"] }, { keywords: [] }];
    expect(byKeywords(entries, [])).toBe(entries);
    expect(byKeywords(entries, ["flow"]).length).toBe(2);
    expect(byKeywords(entries, ["flow", "Heat"]).length).toBe(1);
    expect(toggled(["a"], "b")).toEqual(["a", "b"]);
    expect(toggled(["a", "b"], "a")).toEqual(["b"]);
  });
});

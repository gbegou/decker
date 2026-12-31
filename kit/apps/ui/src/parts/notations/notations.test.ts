import { describe, expect, it } from "vitest";
import type { EntryEdit } from "../../wire/EntryEdit";
import type { MacroReview } from "../../wire/MacroReview";
import type { NotationRow } from "../../wire/NotationRow";
import {
  allGroups,
  allKeywords,
  complete,
  emptyEntry,
  filterRows,
  firstText,
  formulaUse,
  filterLibrary,
  insertionOf,
  isPerLanguage,
  isUnused,
  languageProblem,
  librarySections,
  sameEverywhere,
  spellingIn,
  textIn,
  withDefault,
  withSpelling,
  withText,
  itemsOf,
  moveTarget,
  nameProblem,
  sampleOf,
  sectionsOf,
  symbolLine,
  keywordCounts,
  keywordsOf,
  withKeywords,
  takenAtFirst,
} from "./notations";

/** A row with what a test cares about. */
function row(name: string, over: Partial<EntryEdit> = {}, uses = 0, symbol = name.slice(0, 1)): NotationRow {
  const at = { type: "Document" as const, value: { block: 1, part: { type: "Body" as const }, offset: 0 } };
  const entry = { ...emptyEntry(), name, symbol: [{ language: "en", latex: symbol, typst: symbol }], ...over };
  const used = Array.from({ length: uses }, () => ({ name, kind: "Formula" as const, at, context: name }));
  return { entry, uses: used, in_library: null, differs: false };
}

/** Texts in the languages of a test. */
function said(...texts: [string, string][]): { language: string; text: string }[] {
  return texts.map(([language, text]) => ({ language, text }));
}

const ROWS = [
  row("velocity", { description: said(["en", "Flow speed"]), group: "flow" }, 2, "u"),
  row("pressure", { group: "" }, 0, "p"),
  row("density", { description: said(["en", "Mass per volume"]), group: "flow", keywords: ["fluid"] }, 0, "rho"),
];

describe("names", () => {
  it("need two letters, no digit, at most one prefix", () => {
    expect(nameProblem("velocity", [])).toBeNull();
    expect(nameProblem("blq.thickness", [])).toBeNull();
    expect(nameProblem("", [])).toBe("empty");
    expect(nameProblem("x", [])).toBe("form");
    expect(nameProblem("x1", [])).toBe("form");
    expect(nameProblem("a.b.c", [])).toBe("form");
    expect(nameProblem("velocity", ["velocity"])).toBe("taken");
  });
});

describe("search", () => {
  it("offers the keywords in use, and keeps what has all those chosen", () => {
    const more = [...ROWS, row("speed", { keywords: ["fluid", "wave"] })];
    expect(keywordCounts(more)).toEqual([{ keyword: "fluid", count: 2 }, { keyword: "wave", count: 1 }]);
    expect(withKeywords(more, ["fluid", "wave"]).map((one) => one.entry.name)).toEqual(["speed"]);
    expect(withKeywords(more, [])).toEqual(more);
  });

  it("looks in names, symbols, words and keywords, every word of the query", () => {
    expect(filterRows(ROWS, "").length).toBe(3);
    expect(filterRows(ROWS, "rho").map((one) => one.entry.name)).toEqual(["density"]);
    expect(filterRows(ROWS, "mass volume").map((one) => one.entry.name)).toEqual(["density"]);
    expect(filterRows(ROWS, "FLUID").length).toBe(1);
    expect(filterRows(ROWS, "nothing")).toEqual([]);
  });
});

describe("groups", () => {
  it("come in the order of the file, with the loose rows last", () => {
    const sections = sectionsOf(ROWS, [
      { key: "flow", title: said(["en", "Flow"]) },
      { key: "empty", title: said(["en", "Nothing here"]) },
    ]);
    expect(sections.map((one) => [one.key, one.rows.length])).toEqual([["flow", 2], ["", 1]]);
    expect(sections[0]?.title).toBe("Flow");
  });

  it("a row of a group the file does not have is shown among the loose ones", () => {
    const sections = sectionsOf([row("lonely", { group: "gone" })], []);
    expect(sections.length).toBe(1);
  });
});

describe("what an entry says and puts in the text", () => {
  it("a notation with arguments is used with placeholders", () => {
    expect(formulaUse(row("norm", { arguments: 2 }).entry)).toBe("norm(x, y)");
    expect(formulaUse(row("velocity").entry)).toBe("velocity");
  });

  it("an acronym is inserted as an acronym, a notation as a formula", () => {
    expect(insertionOf(row("velocity").entry).kind).toEqual({ type: "Math", value: { source: "velocity" } });
    const acronym = row("dns", { kind: "Acronym", short: said(["en", "DNS"]), long: said(["en", "direct numerical simulation"]) }).entry;
    expect(insertionOf(acronym).kind).toEqual({ type: "Acronym", value: { key: "dns", form: "Auto" } });
    expect(symbolLine(acronym)).toBe("DNS — direct numerical simulation");
  });

  it("is shown in the language of the document, else in that of the file", () => {
    const tangent = { ...emptyEntry(), symbol: [{ language: "en", latex: "", typst: "tan" }, { language: "fr", latex: "", typst: "tg" }] };
    expect([symbolLine(tangent), symbolLine(tangent, "fr"), symbolLine(tangent, "de")]).toEqual(["tan", "tg", "tan"]);
    expect(sampleOf(tangent, "fr")?.typst).toBe("tg");
    const both = said(["en", "Speed"], ["fr", "Vitesse"]);
    expect([firstText(both), firstText(both, "fr"), firstText(both, "de")]).toEqual(["Speed", "Vitesse", "Speed"]);
  });

  it("is complete with a symbol, or a short form for a word", () => {
    expect(complete(emptyEntry(), "en")).toBe(false);
    expect(complete(row("speed", {}, 0, "x").entry, "en")).toBe(true);
    expect(complete({ ...emptyEntry("Acronym"), short: said(["en", "CFD"]) }, "en")).toBe(true);
    // A symbol that exists only in another language is not enough: the default needs one.
    expect(complete({ ...emptyEntry(), symbol: [{ language: "fr", latex: "", typst: "v" }] }, "en")).toBe(false);
  });

  it("is unused when nothing uses it", () => {
    expect(ROWS.map(isUnused)).toEqual([false, true, true]);
  });
});

describe("the review of a preamble", () => {
  /** A review with a status. */
  function review(name: string, status: MacroReview["status"]): MacroReview {
    const entry = status === "CannotConvert" ? null : { ...emptyEntry(), name };
    return { name, arguments: 0, body: "x", typst: "x", status, reason: "", entry };
  }
  const REVIEWS = [review("fresh", "New"), review("same", "Same"), review("clash", "Conflict"), review("odd", "CannotConvert")];

  it("takes the new ones at first", () => {
    expect(takenAtFirst(REVIEWS)).toEqual(["fresh"]);
  });

  it("imports what is chosen and can be taken; a conflict replaces", () => {
    const items = itemsOf(REVIEWS, ["fresh", "same", "clash", "odd"]);
    expect(items.map((item) => [item.entry.name, item.replace])).toEqual([["fresh", false], ["clash", true]]);
    expect(itemsOf(REVIEWS, [])).toEqual([]);
  });
});

describe("order", () => {
  it("moves among the entries of its own kind", () => {
    const rows = [row("aaa"), row("bbb"), row("ccc"), row("dns", { kind: "Acronym" })];
    expect(moveTarget(rows, "bbb", "up")).toEqual({ before: "aaa" });
    expect(moveTarget(rows, "aaa", "up")).toBeNull();
    expect(moveTarget(rows, "aaa", "down")).toEqual({ before: "ccc" });
    expect(moveTarget(rows, "bbb", "down")).toEqual({ before: null });
    expect(moveTarget(rows, "ccc", "down")).toBeNull();
    expect(moveTarget(rows, "dns", "down")).toBeNull();
  });

  it("keywords are read from a line", () => {
    expect(keywordsOf(" fluid, flow ,,")).toEqual(["fluid", "flow"]);
  });
});

describe("texts per language", () => {
  const LANGUAGES = ["en", "fr"];

  it("one text is set without touching the others, in the order of the languages", () => {
    const both = withText(said(["fr", "Vitesse"]), "en", "Speed", LANGUAGES);
    expect(both).toEqual(said(["en", "Speed"], ["fr", "Vitesse"]));
    expect(withText(both, "fr", "  ", LANGUAGES)).toEqual(said(["en", "Speed"]));
    expect(textIn(both, "fr")).toBe("Vitesse");
    expect(textIn(both, "de")).toBe("");
  });

  it("a symbol is the same everywhere until it is made different per language", () => {
    const one = [{ language: "en", latex: "u", typst: "u" }];
    expect(isPerLanguage(one)).toBe(false);
    const two = withSpelling(one, "fr", { latex: "v", typst: "v" }, LANGUAGES);
    expect(isPerLanguage(two)).toBe(true);
    expect(spellingIn(two, "fr")?.typst).toBe("v");
    // Emptying the French box takes French out; emptying the default's keeps its box.
    expect(withSpelling(two, "fr", { latex: "", typst: "" }, LANGUAGES)).toEqual(one);
    expect(withSpelling(one, "en", { latex: "", typst: "" }, LANGUAGES)).toEqual([{ language: "en", latex: "", typst: "" }]);
    // Back to one symbol: the default language's stays.
    expect(sameEverywhere(two, LANGUAGES)).toEqual(one);
  });

  it("a language code is a code, once; the default can be changed", () => {
    expect(languageProblem("fr", ["en"])).toBeNull();
    expect(languageProblem("pt-BR", ["en"])).toBeNull();
    expect(languageProblem("", ["en"])).toBe("empty");
    expect(languageProblem("en GB", ["en"])).toBe("form");
    expect(languageProblem("typst", ["en"])).toBe("form");
    expect(languageProblem("en", ["en"])).toBe("taken");
    expect(withDefault(["en", "fr", "de"], "fr")).toEqual(["fr", "en", "de"]);
    expect(withDefault(["en"], "xx")).toEqual(["en"]);
  });
});

describe("the library file in the list", () => {
  const ENTRIES = [
    { name: "velocity", kind: "Notation" as const, summary: "u", description: "Flow speed", group: "flow", keywords: ["fluid"], in_document: true, differs: false },
    { name: "mach", kind: "Notation" as const, summary: "Ma", description: "", group: "", keywords: [], in_document: false, differs: false },
  ];

  it("is searched in names, summaries, words and keywords", () => {
    expect(filterLibrary(ENTRIES, "").length).toBe(2);
    expect(filterLibrary(ENTRIES, "speed").map((one) => one.name)).toEqual(["velocity"]);
    expect(filterLibrary(ENTRIES, "FLUID").length).toBe(1);
    expect(filterLibrary(ENTRIES, "nothing")).toEqual([]);
  });

  it("is grouped as the library's groups say, the loose entries last", () => {
    const sections = librarySections(ENTRIES, [{ key: "flow", title: said(["en", "Flow"]) }]);
    expect(sections.map((one) => [one.key, one.title, one.entries.length])).toEqual([["flow", "Flow", 1], ["", "", 1]]);
  });

  it("offers the groups and the keywords of both, the document's first", () => {
    const own = [{ key: "flow", title: [] }];
    const theirs = [{ key: "flow", title: [] }, { key: "wall", title: [] }];
    expect(allGroups(own, theirs).map((one) => [one.group.key, one.fromLibrary])).toEqual([["flow", false], ["wall", true]]);
    expect(allKeywords({ rows: ROWS, library_keywords: ["numerics", "fluid"] })).toEqual(["fluid", "numerics"]);
    expect(allKeywords(null)).toEqual([]);
  });
});

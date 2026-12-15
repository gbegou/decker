import { describe, expect, it } from "vitest";
import type { EntryEdit } from "../../wire/EntryEdit";
import type { MacroReview } from "../../wire/MacroReview";
import type { NotationRow } from "../../wire/NotationRow";
import {
  complete,
  emptyEntry,
  filterRows,
  formulaUse,
  insertionOf,
  isUnused,
  itemsOf,
  moveTarget,
  nameProblem,
  sectionsOf,
  symbolLine,
  tagsOf,
  takenAtFirst,
} from "./notations";

/** A row with what a test cares about. */
function row(name: string, over: Partial<EntryEdit> = {}, uses = 0): NotationRow {
  const at = { block: 1, part: { type: "Body" as const }, offset: 0 };
  const entry = { ...emptyEntry(), name, typst: name.slice(0, 1), ...over };
  return { entry, uses: Array.from({ length: uses }, () => ({ name, kind: "Formula" as const, at, context: name })) };
}

const ROWS = [
  row("velocity", { typst: "u", description: "Flow speed", group: "flow" }, 2),
  row("pressure", { typst: "p", group: "" }),
  row("density", { typst: "rho", description: "Mass per volume", group: "flow", tags: ["fluid"] }),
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
  it("looks in names, symbols, words and tags, every word of the query", () => {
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
      { key: "flow", title: "Flow" },
      { key: "empty", title: "Nothing here" },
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
    const acronym = row("dns", { kind: "Acronym", short: "DNS", long: "direct numerical simulation" }).entry;
    expect(insertionOf(acronym).kind).toEqual({ type: "Acronym", value: { key: "dns", form: "Auto" } });
    expect(symbolLine(acronym)).toBe("DNS — direct numerical simulation");
  });

  it("is complete with a symbol, or a short form for a word", () => {
    expect(complete(emptyEntry())).toBe(false);
    expect(complete({ ...emptyEntry(), typst: "x" })).toBe(true);
    expect(complete({ ...emptyEntry("Acronym"), short: "CFD" })).toBe(true);
  });

  it("is unused when nothing uses it", () => {
    expect(ROWS.map(isUnused)).toEqual([false, true, true]);
  });
});

describe("the review of a preamble", () => {
  /** A review with a status. */
  function review(name: string, status: MacroReview["status"]): MacroReview {
    const entry = status === "CannotConvert" ? null : { ...emptyEntry(), name, typst: "x", latex: "x" };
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

  it("tags are read from a line", () => {
    expect(tagsOf(" fluid, flow ,,")).toEqual(["fluid", "flow"]);
  });
});

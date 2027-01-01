// Tests of the plain helpers of the macros front end.

import { describe, expect, it } from "vitest";
import { failureTitle, macroFileName, outputLines } from "./macros";

describe("macroFileName", () => {
  it("keeps letters and digits and joins words with underscores", () => {
    expect(macroFileName("  Fix my Figures! ")).toBe("fix_my_figures");
  });
  it("gives nothing when nothing is usable", () => {
    expect(macroFileName("…")).toBe("");
  });
});

describe("failureTitle", () => {
  it("adds the line when known", () => {
    const end = { outcome: "Failed", message: "boom\nmore", line: 4, restored: true, changed: false } as const;
    expect(failureTitle(end)).toBe("boom (line 4)");
    expect(failureTitle({ ...end, line: null })).toBe("boom");
  });
});

describe("outputLines", () => {
  it("drops the empty last line", () => {
    expect(outputLines("a\nb\n")).toEqual(["a", "b"]);
    expect(outputLines("a")).toEqual(["a"]);
  });
});

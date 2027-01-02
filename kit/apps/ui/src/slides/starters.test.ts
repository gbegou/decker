// Tests of the starters of Typst elements and of the list of variables.

import { describe, expect, it } from "vitest";
import { CETZ, lineBox, starter, VARIABLES, written } from "./starters";

describe("starters", () => {
  it("import the bundled packages they use", () => {
    expect(starter("figure")).toContain(`#import "${CETZ}"`);
    expect(starter("plot")).toContain("cetz-plot");
    expect(starter("plot")).toContain("plot.add");
    expect(starter("code")).toContain("```python");
    // On a dark layout the axes are in the color of its text, not black.
    for (const what of ["figure", "plot"] as const) expect(starter(what)).toContain("text.fill");
  });

  it("draw a plot as large as its box", () => {
    expect(starter("plot")).toContain("#let size = (frame.width - 72pt, frame.height - 42pt)");
    expect(starter("plot")).toContain("plot.plot(size: size,");
  });

  it("write variables between double braces", () => {
    expect(VARIABLES).toContain("slide");
    expect(written("section")).toBe("{{section}}");
    const box = lineBox(written("slide"));
    expect(box.type).toBe("Text");
    expect(JSON.stringify(box)).toContain("{{slide}}");
  });
});

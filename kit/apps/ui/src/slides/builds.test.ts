// Tests of the builds panel's reckonings: the steps its buttons make and the timeline.

import { describe, expect, it } from "vitest";
import type { Element } from "../wire/Element";
import type { Slide } from "../wire/Slide";
import { isStartHide, made, stepAt, stepWord, timelineRows } from "./builds";

const element = (id: number, name: string, steps: ReturnType<typeof stepAt>[]): Element =>
  ({
    id,
    attrs: { name, rect: { x: 0, y: 0, width: 100, height: 50 }, rotation: 0, steps, language: null, locked: false, hidden: false },
    kind: { type: "Formula", value: { source: "x", size: null, color: null } },
  }) as Element;

describe("builds", () => {
  it("names what a step does", () => {
    expect(stepWord(stepAt(1, { opacity: 1 }))).toBe("builds.appears");
    expect(stepWord(made.disappear(2))).toBe("builds.disappears");
    expect(stepWord(made.move(2, { x: 0, y: 0, width: 100, height: 10 }))).toBe("builds.moves");
    expect(stepWord(made.spin(2, 0))).toBe("builds.turns");
    expect(stepWord(made.emphasis(3, { red: 255, green: 0, blue: 0 }))).toBe("builds.colours");
    expect(isStartHide(stepAt(0, { opacity: 0 }))).toBe(true);
    expect(made.move(1, { x: 10, y: 0, width: 100, height: 10 }).changes.rect?.x).toBe(30);
  });

  it("lists the builds of a slide click by click, in the order they play", () => {
    const a = element(1, "Curve", [stepAt(0, { opacity: 0 }), stepAt(1, { opacity: 1 }), { ...made.disappear(3), order: 1 }]);
    const b = element(2, "Arrow", [stepAt(3, { opacity: 1 })]);
    const rows = timelineRows({ elements: [a, b] } as unknown as Slide);
    expect(rows.map((row) => [row.click, row.entries.map((entry) => entry.label)])).toEqual([
      [1, ["Curve"]],
      [2, []],
      [3, ["Arrow", "Curve"]],
    ]);
    expect(rows[2]!.entries[1]!.index).toBe(2);
  });
});

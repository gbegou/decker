// Tests of the small reckonings of the Arrange menu.

import { describe, expect, it } from "vitest";
import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import { keptRatio, labelOf, sameKind, rotatedBy } from "./arrange";

describe("arranging", () => {
  it("rotates by quarters and stays between -180 and 180", () => {
    expect(rotatedBy(0, 90)).toBe(90);
    expect(rotatedBy(90, 90)).toBe(180);
    expect(rotatedBy(180, 90)).toBe(-90);
    expect(rotatedBy(0, -90)).toBe(-90);
  });

  it("finds the elements of a kind outside groups", () => {
    const frame = (element: number, group: number | null): ElementFrame =>
      ({ element, group, rect: { x: 0, y: 0, width: 1, height: 1 }, rotation: 0 }) as ElementFrame;
    const kinds: Record<number, string> = { 1: "Shape", 2: "Text", 3: "Shape", 4: "Shape" };
    const element = (id: number) => ({ id, kind: { type: kinds[id] } }) as unknown as Element;
    expect(sameKind([frame(1, null), frame(2, null), frame(3, null), frame(4, 9)], element, "Shape")).toEqual([1, 3]);
  });

  it("names an element by its name, else its kind and the start of its text", () => {
    const formula = { attrs: { name: "" }, kind: { type: "Formula", value: { source: "E = m c^2" } } } as unknown as Element;
    expect(labelOf(formula)).toBe("Formula “E = m c^2”");
    expect(labelOf({ ...formula, attrs: { ...formula.attrs, name: "Energy" } })).toBe("Energy");
  });

  it("keeps the proportions of a rectangle resized by one side", () => {
    const before = { x: 0, y: 0, width: 200, height: 100 };
    expect(keptRatio(before, { ...before, width: 100 })).toEqual({ x: 0, y: 0, width: 100, height: 50 });
    expect(keptRatio(before, { ...before, height: 200 })).toEqual({ x: 0, y: 0, width: 400, height: 200 });
    expect(keptRatio(before, { ...before, x: 5 })).toEqual({ ...before, x: 5 });
  });
});

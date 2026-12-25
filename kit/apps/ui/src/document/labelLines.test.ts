import { expect, test } from "vitest";
import type { LabelMark } from "../wire/LabelMark";
import { LINE, labelLines } from "./labelLines";

const mark = (name: string, page: number, top: number, right = false) => ({ name, page, top, right }) as LabelMark;

test("labels of one margin are written one under the other when they are too close", () => {
  const marks = [mark("a", 0, 50), mark("b", 0, 52), mark("c", 0, 52, true), mark("d", 0, 53), mark("e", 0, 300), mark("f", 1, 50)];
  const tops = labelLines(marks, 0, 2).map((line) => [line.mark.name, line.top]);
  expect(tops).toEqual([["a", 100], ["b", 100 + LINE], ["c", 104], ["d", 100 + 2 * LINE], ["e", 600]]);
  expect(labelLines(marks, 1, 2)).toHaveLength(1);
});

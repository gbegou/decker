import { expect, test } from "vitest";
import { plainOf, textOf } from "./plain";

test("plain characters go to a field and come back as the same text", () => {
  const title = textOf("Deep water");
  expect(plainOf(title)).toBe("Deep water");
  expect(plainOf(textOf(""))).toBe("");
  expect(textOf("")).toEqual([]);
});

test("a text with more than plain characters is not put in a field", () => {
  const title = textOf("Deep water");
  const formula = { kind: { type: "Math" as const, value: { source: "x" } }, revision: null, comments: [] };
  expect(plainOf([...title, formula])).toBeNull();
  const run = title[0]!;
  if (run.kind.type !== "Run") throw new Error("a run was made");
  const italic = { ...run, kind: { ...run.kind, value: { ...run.kind.value, style: { ...run.kind.value.style, italic: true } } } };
  expect(plainOf([italic])).toBeNull();
});

import { expect, test } from "vitest";
import { isMissing, notCopied } from "./fonts.svelte";

test("a font that is not there is said, once the fonts are known", () => {
  const known = { names: ["Fira Sans", "Libertinus Serif"], math: ["Fira Math"], mathFolder: ["Tide Math"] };
  expect(isMissing("Garamond-Math", known)).toBe(true);
  for (const name of ["fira sans", " Fira Math ", "Tide Math", "", null, undefined]) expect(isMissing(name, known), String(name)).toBe(false);
  expect(isMissing("Garamond-Math", { names: [], math: [], mathFolder: [] })).toBe(false);
});

test("a font of the computer is offered until the document has it", () => {
  const known = { names: ["Fira Sans"], math: ["Fira Math"], mathFolder: ["Tide Math"], computer: ["Asana Math", "Fira Math", "Tide Math"] };
  expect(notCopied(known)).toEqual(["Asana Math"]);
});

import { expect, test } from "vitest";
import { isMissing } from "./fonts.svelte";

test("a font that is not there is said, once the fonts are known", () => {
  const known = { names: ["Fira Sans", "Libertinus Serif"], math: ["Fira Math"] };
  expect(isMissing("Garamond-Math", known)).toBe(true);
  for (const name of ["fira sans", " Fira Math ", "", null, undefined]) expect(isMissing(name, known), String(name)).toBe(false);
  expect(isMissing("Garamond-Math", { names: [], math: [] })).toBe(false);
});

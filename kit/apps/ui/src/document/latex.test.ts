import { expect, test } from "vitest";
import { hasLatex, isLatexFormula } from "./latex";

test("a formula of LaTeX is known by what surrounds it", () => {
  for (const formula of ["$x^2$", "$$ a = b $$", "\\(x\\)", "\\[ x \\]\n", "\\begin{align*} a &= b \\end{align*}"]) {
    expect(isLatexFormula(formula), formula).toBe(true);
  }
  for (const text of ["It costs $5 and $6 more", "$a$ and $b$", "\\begin{table}\\end{table}", "words"]) {
    expect(isLatexFormula(text), text).toBe(false);
  }
});

test("in the field of a formula, a command tells LaTeX from Typst", () => {
  expect(hasLatex("\\frac{a}{b}")).toBe(true);
  expect(hasLatex("a / b \\ c")).toBe(false);
  expect(hasLatex("alpha \\& beta")).toBe(false);
});

import { expect, test } from "vitest";
import { colorAround, colored, displayed, isDisplayed, notDisplayed, uncolored } from "./formulaLooks";

const RED = '#rgb("#c0392b")';
/** The stretch of a formula that holds a text. */
const of = (source: string, text: string) => ({ start: source.indexOf(text), end: source.indexOf(text) + text.length });

test("a formula is displayed, and is as before when it no longer is", () => {
  for (const source of ["sum_i x_i", "f(x), g(x; y)", "a &= b \\\n &= c", '"if" x, "a, b"', "a : b"]) {
    const shown = displayed(source);
    expect(isDisplayed(shown), shown).toBe(true);
    expect(isDisplayed(source)).toBe(false);
    expect(displayed(shown)).toBe(shown);
    expect(notDisplayed(shown).replace(/\s+/g, " ")).toBe(source.replace("&= b", "& = b").replace("&= c", "& = c").replace(/\s+/g, " "));
  }
  expect(displayed("f(x), g")).toBe("display(f(x)\\, g)");
  expect(isDisplayed("")).toBe(false);
  expect(isDisplayed("display(a) + display(b)")).toBe(false);
});

test("a displayed formula in a color is displayed", () => {
  const source = `text(fill: ${RED}, display(a\\, b))`;
  expect(isDisplayed(source)).toBe(true);
  expect(notDisplayed(source)).toBe(`text(fill: ${RED}, a\\, b)`);
});

test("the part selected is put in a color", () => {
  const source = "rho = m / V";
  expect(colored(source, of(source, "m"), "#theme.accent")).toBe("rho = text(fill: #theme.accent, m) / V");
  expect(colored(source, { start: 2, end: 2 }, RED)).toBe(`text(fill: ${RED}, rho = m / V)`);
});

test("half a name or a parenthesis left open is completed", () => {
  const source = "sqrt(x + y) + (a, b)/2";
  expect(colored(source, of(source, "qrt"), "#red")).toBe("text(fill: #red, sqrt(x + y)) + (a, b)/2");
  expect(colored(source, of(source, "x + y)"), "#red")).toBe("text(fill: #red, sqrt(x + y)) + (a, b)/2");
  expect(colored(source, of(source, "(a, b)"), "#red")).toBe("sqrt(x + y) + (text(fill: #red, a\\, b))/2");
  expect(colored("x^(n+1)", { start: 2, end: 7 }, "#red")).toBe("x^(text(fill: #red, n+1))");
});

test("a part in a color takes another, or none", () => {
  const source = `x + text(fill: ${RED}, a\\, b)`;
  const caret = { start: source.indexOf("a\\"), end: source.indexOf("a\\") };
  expect(colorAround(source, caret)?.color).toBe(RED);
  expect(colorAround(source, { start: 0, end: 0 })).toBeNull();
  expect(colored(source, caret, "#theme.accent")).toBe("x + text(fill: #theme.accent, a\\, b)");
  expect(uncolored(source, caret)).toBe("x + a, b");
  expect(uncolored("x", { start: 0, end: 1 })).toBe("x");
});

import { expect, test } from "vitest";
import { amountOf, valueProblem } from "./values";

test("a value is a number when it reads as one, and a word otherwise", () => {
  expect(["0.25", " 0,25", "-3", "−1.5e-3", ".5", "water", "1,000,000", "3 m"].map(amountOf)).toEqual([0.25, 0.25, -3, -0.0015, 0.5, "water", "1,000,000", "3 m"]);
});

test("a name has letters and digits, starts with a letter and is not taken", () => {
  expect(["D1", "1D", "a_b", "", "L"].map((name) => valueProblem(name, ["L"]))).toEqual([null, "form", "form", "form", "taken"]);
});

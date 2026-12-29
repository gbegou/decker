import { expect, test } from "vitest";
import { say } from "../words/words";
import { referenceForms } from "./atoms";

const shown = (...of: Parameters<typeof referenceForms>) => Object.values(referenceForms(...of)).map((words) => say(words));

test("the ways to print a cross-reference are shown by what it is to, and parentheses are for equations", () => {
  expect(shown("eq:energy", "Full")).toEqual(["Equation (3)", "3", "(3)", "Page number"]);
  expect(shown("tbl:sizes", "Full")).toEqual(["Table 3", "3", "Page number"]);
  expect(shown("fig:tank", "Full")).toEqual(["Figure 3", "3", "Page number"]);
  // One written so in the source stays what it is.
  expect(shown("fig:tank", "Parens")).toContain("(3)");
});

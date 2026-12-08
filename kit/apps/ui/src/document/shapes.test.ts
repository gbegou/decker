import { expect, test } from "vitest";
import { choiceOf, SHAPES } from "./shapes";

test("a shape of the list is found by its value", () => {
  expect(choiceOf({ type: "Heading", value: 2 })?.key).toBe("heading2");
  expect(choiceOf({ type: "Item", value: { ordered: true } })?.key).toBe("numbers");
});

test("a shape the list does not offer is not found", () => {
  expect(choiceOf({ type: "Heading", value: 5 })).toBeNull();
  expect(choiceOf({ type: "Theorem", value: "conjecture" })).toBeNull();
  expect(choiceOf({ type: "Theorem", value: "lemma" })?.key).toBe("lemma");
});

test("every entry has a key of its own", () => {
  expect(new Set(SHAPES.map((choice) => choice.key)).size).toBe(SHAPES.length);
});

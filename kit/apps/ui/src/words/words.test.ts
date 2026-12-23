import { expect, test } from "vitest";
import { en } from "./en";
import { say } from "./words";

test("a count of one takes the singular", () => {
  expect(say("notations.uses", { count: 1 })).toBe("1 use");
  expect(say("notations.uses", { count: 0 })).toBe("0 uses");
  expect(say("bibliography.count", { count: 2 })).toBe("2 works");
});

test("no words put a plural straight after a number", () => {
  // "{count} works" reads "1 works": the plural goes in a hole of its own.
  const wrong = Object.entries(en).filter(([, words]) => /\{count\} [a-z]+s\b/.test(words));
  expect(wrong).toEqual([]);
});

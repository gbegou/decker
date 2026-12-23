import { expect, test } from "vitest";
import { en, parts } from "./en";
import { say } from "./words";

test("a count of one takes the singular", () => {
  expect(say("notations.uses", { count: 1 })).toBe("1 use");
  expect(say("notations.uses", { count: 0 })).toBe("0 uses");
  expect(say("slideStatus.slides", { count: 2 })).toBe("2 slides");
});

test("no words put a plural straight after a number", () => {
  // "{count} slides" reads "1 slides": the plural goes in a hole of its own.
  const wrong = Object.entries(en).filter(([, { text }]) => /\{count\} [a-z]+s\b/.test(text));
  expect(wrong).toEqual([]);
});

test("a name is in one file only", () => {
  const names = Object.values(parts).flatMap((part) => Object.keys(part));
  expect(names.filter((name, rank) => names.indexOf(name) !== rank)).toEqual([]);
});

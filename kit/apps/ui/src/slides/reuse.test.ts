import { expect, test } from "vitest";
import { chosenAfter, incomplete } from "./reuse.svelte";

test("a press adds a slide or takes it out, and Shift adds a row of them", () => {
  const one = chosenAfter(new Set(), 2, null);
  expect([...one]).toEqual([2]);
  expect([...chosenAfter(one, 2, null)]).toEqual([]);
  expect([...chosenAfter(one, 5, 2)].sort()).toEqual([2, 3, 4, 5]);
  expect([...chosenAfter(one, 0, 2)].sort()).toEqual([0, 1, 2]);
});

test("the person is told only when something did not come along", () => {
  const all = { missing: [], notations: [], definitions: [], layouts: [], kept: 0 };
  expect(incomplete(all)).toBe(false);
  expect(incomplete({ ...all, notations: ["speed"] })).toBe(true);
});

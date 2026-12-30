import { expect, test } from "vitest";
import { markOf, placeOf, tagsAt } from "./showIn";

test("the place of a slide follows from its tags, and changing it keeps those of other editions", () => {
  expect([[], ["talk"], ["handout", "short"], ["draft"], ["short"], ["talk", "handout"]].map(placeOf)).toEqual(["both", "talk", "handout", "draft", "own", "both"]);
  expect(tagsAt(["talk", "short"], "handout")).toEqual(["handout", "short"]);
  expect(tagsAt(["talk", "short"], "both")).toEqual(["talk", "handout", "short"]);
  expect(tagsAt(["talk"], "both")).toEqual([]);
  expect(tagsAt(["talk", "short"], "own")).toEqual(["short"]);
  expect(tagsAt(["talk", "short"], "draft")).toEqual(["draft"]);
});

test("a thumbnail has the mark of a slide that is not in both", () => {
  expect([[], ["talk"], ["draft"], ["short", "long"]].map((only) => markOf(only)?.sign)).toEqual([undefined, "T", "D", "short, long"]);
});

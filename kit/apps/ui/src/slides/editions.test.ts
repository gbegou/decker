import { expect, test } from "vitest";
import { newEdition } from "../document/editions.svelte";
import type { SlidesModel } from "../wire/SlidesModel";
import { editionsOf, ownEditions, shownNumber, slidesIn } from "./editions";

/** What the session sends of a presentation: the slides of each edition, and the numbers of each slide. */
function sent(editions: Record<string, number[]>, numbers: [string | null, string | null][], only: string[][] = []): SlidesModel {
  return {
    slides: numbers.map((_, rank) => ({ id: rank + 1, attrs: { only: only[rank] ?? [] } })),
    shown: {
      editions: Object.entries(editions).map(([id, slides]) => ({ edition: newEdition(id), slides })),
      numbers: numbers.map(([talk, handout], rank) => ({ slide: rank + 1, talk, handout })),
    },
  } as unknown as SlidesModel;
}

test("the slides of an edition are those the session sent, and one that is gone is the talk", () => {
  const model = sent({ talk: [1, 2], handout: [1], short: [1, 3], all: [1, 2, 3, 4] }, []);
  expect([null, "handout", "short", "all", "gone"].map((id) => slidesIn(model, id))).toEqual([[1, 2], [1], [1, 3], [1, 2, 3, 4], [1, 2]]);
  expect(ownEditions(model).map((one) => one.id)).toEqual(["short"]);
  expect(editionsOf(null)).toEqual([]);
});

test("the status bar gives the talk number, and the handout number beside when it differs", () => {
  const model = sent(
    { talk: [1, 4, 5], handout: [2, 3, 4], all: [1, 2, 3, 4, 5, 6] },
    [["1", null], [null, "1.1"], [null, "2"], ["2", "3"], ["3", "3"], [null, null]],
    [[], [], [], [], [], ["draft"]],
  );
  expect([1, 2, 3, 4, 5, 6, 9].map((id) => shownNumber(model, id))).toEqual([
    { words: "slideStatus.shown", values: { number: "1", count: 3 } },
    { words: "slideStatus.shownBetween", values: { number: "1.1" } },
    { words: "slideStatus.shownHandout", values: { number: "2", count: 3 } },
    { words: "slideStatus.shownBoth", values: { number: "2", handout: "3", count: 3 } },
    { words: "slideStatus.shown", values: { number: "3", count: 3 } },
    { words: "slideStatus.shownDraft", values: {} },
    null,
  ]);
});

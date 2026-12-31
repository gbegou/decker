import { expect, test } from "vitest";
import { newEdition, toggled } from "../document/editions.svelte";
import type { SlidesModel } from "../wire/SlidesModel";
import { editionsOf, markOf, ownEditions, shownNumber, slidePlaces, slidesIn, tagsInUse, usualEdition } from "./editions";

/** What the session sends of a presentation: the slides of each edition, and the numbers of each slide. */
function sent(editions: Record<string, number[]>, numbers: [string | null, string | null][], only: string[][] = []): SlidesModel {
  return {
    slides: numbers.map((_, rank) => ({ id: rank + 1, attrs: { only: only[rank] ?? [] } })),
    shown: {
      editions: Object.entries(editions).map(([id, slides]) => ({ edition: newEdition(id), slides })),
      numbers: numbers.map(([talk, handout], rank) => ({ slide: rank + 1, talk, handout, title: rank === 0 ? "Waves" : "" })),
    },
  } as unknown as SlidesModel;
}

test("the slides of an edition are those the session sent, and one that is gone is the talk", () => {
  const model = sent({ talk: [1, 2], handout: [1], short: [1, 3], all: [1, 2, 3, 4] }, []);
  expect([null, "handout", "short", "all", "gone"].map((id) => slidesIn(model, id))).toEqual([[1, 2], [1], [1, 3], [1, 2, 3, 4], [1, 2]]);
  expect(ownEditions(model).map((one) => one.id)).toEqual(["short"]);
  expect(editionsOf(null)).toEqual([]);
});

test("the palette has every slide, and says which ones the edition seen leaves out", () => {
  const model = sent({ talk: [1], handout: [1, 2], all: [1, 2, 3] }, [["1", "1"], [null, "1.1"], [null, null]]);
  const went: number[] = [];
  const said = (seen: string | null) => slidePlaces(model, seen, (slide) => went.push(slide)).map(({ name, aside }) => [name, aside]);
  expect(said("handout")).toEqual([["Slide 1: Waves", undefined], ["Slide 1.1", undefined], ["Slide without title", "not in Handout"]]);
  expect(said(null).map(([, aside]) => aside)).toEqual([undefined, undefined, undefined]);
  slidePlaces(model, null, (slide) => went.push(slide))[1]?.go();
  expect(went).toEqual([2]);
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

test("nothing chosen is everywhere, and a draft is in no edition", () => {
  expect(toggled([], "talk")).toEqual(["talk"]);
  expect(toggled(["talk"], "handout")).toEqual(["talk", "handout"]);
  expect(toggled(["talk"], "talk")).toEqual([]);
  expect(toggled(["talk", "short"], "draft")).toEqual(["draft"]);
  expect(toggled(["draft"], "short")).toEqual(["short"]);
});

test("a thumbnail has a letter for each tag decker knows, and the names of the others", () => {
  expect([[], ["talk"], ["draft"], ["short", "long"], ["handout", "short", "talk"]].map((only) => markOf(only)?.sign)).toEqual([undefined, "T", "D", "short, long", "T H short"]);
  expect(markOf(["draft"])?.tip).toBe("Draft");
  expect(markOf(["talk", "short"])?.tip).toBe("Shown in Talk, short");
  expect(tagsInUse(sent({ talk: [] }, [["1", "1"], ["2", "2"]], [["talk", "short"], ["draft"]]))).toEqual(["short"]);
});

test("what is presented is the talk, and what is read the handout", () => {
  expect((["Clicks", "Notes", "PowerPoint"] as const).map(usualEdition)).toEqual(["talk", "talk", "talk"]);
  expect((["Slides", { Sheets: { per_page: 2, lines: false } }, "Svg", "TypstProject"] as const).map(usualEdition)).toEqual(["handout", "handout", "handout", "handout"]);
});

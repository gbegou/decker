import { expect, test } from "vitest";
import type { Slide } from "../wire/Slide";
import type { Presentation } from "../wire/Presentation";
import {
  isIn,
  markOf,
  placeOf,
  shownNumber,
  slideNumbers,
  slidesIn,
  tagsAt,
} from "./editions";

/** A slide of an id and its tags, with nothing on it. */
const slide = (id: number, ...only: string[]): Slide => ({
  id,
  attrs: {
    name: "",
    layout: null,
    section: null,
    subsection: null,
    background: null,
    transition: { effect: "Cut", duration: 0 },
    only,
  },
  elements: [],
  notes: [],
});

test("the place of a slide follows from its tags, and changing it keeps those of other editions", () => {
  expect([[], ["talk"], ["handout", "short"], ["draft"], ["short"], ["talk", "handout"]].map(placeOf)).toEqual(["both", "talk", "handout", "draft", "own", "both"]);
  expect(tagsAt(["talk", "short"], "handout")).toEqual(["handout", "short"]);
  expect(tagsAt(["talk", "short"], "both")).toEqual(["talk", "handout", "short"]);
  expect(tagsAt(["talk"], "both")).toEqual([]);
  expect(tagsAt(["talk", "short"], "own")).toEqual(["short"]);
  expect(tagsAt(["talk", "short"], "draft")).toEqual(["draft"]);
  expect([isIn([], "talk"), isIn(["short"], "talk"), isIn(["handout"], "handout")]).toEqual([true, false, true]);
});

test("an edition has the slides that show one of its tags, and those without tags", () => {
  const short = { id: "short", name: "", shows: ["short"], values: "", answers: "space", question_text: false };
  const presentation = { meta: { editions: [short] }, slides: [slide(1), slide(2, "talk"), slide(3, "short"), slide(4, "draft")] } as unknown as Presentation;
  const ids = (edition: string | null) => slidesIn(presentation, edition).map((one) => one.id);
  expect([ids(null), ids("handout"), ids("short"), ids("all"), ids("gone")]).toEqual([[1, 2], [1], [1, 3], [1, 2, 3, 4], [1, 2]]);
});

/** Two slides of the talk, one of the handout between them, a draft. */
const MIXED = [slide(1, "talk"), slide(2, "handout"), slide(3, "draft"), slide(4)];

test("a slide has the same number in the talk and in the handout, and one between two others if it is only there", () => {
  expect([...slideNumbers(MIXED, "talk").entries()]).toEqual([
    [1, { talk: "1", handout: null }],
    [2, { talk: null, handout: "1.1" }],
    [3, { talk: null, handout: null }],
    [4, { talk: "2", handout: "2" }],
  ]);
  const paper = [slide(1, "handout"), slide(2, "handout")];
  expect(slideNumbers(paper, "talk").get(2)).toEqual({ talk: null, handout: "2" });
});

test("the talk and the handout can count their own slides", () => {
  const slides = [slide(5, "handout"), ...MIXED];
  expect(slideNumbers(slides, "each").get(2)).toEqual({ talk: null, handout: "2" });
  expect(slideNumbers(slides, "each").get(4)).toEqual({ talk: "2", handout: "3" });
});

test("the status bar gives the talk number, and the handout number beside when it differs", () => {
  expect(shownNumber(MIXED, "talk", 1)).toEqual({ words: "slideStatus.shown", values: { number: "1", count: 2 } });
  expect(shownNumber(MIXED, "talk", 2)).toEqual({ words: "slideStatus.shownBetween", values: { number: "1.1" } });
  expect(shownNumber(MIXED, "each", 2)).toEqual({ words: "slideStatus.shownHandout", values: { number: "1", count: 2 } });
  expect(shownNumber(MIXED, "talk", 3)).toEqual({ words: "slideStatus.shownDraft", values: {} });
  const differ = [slide(1, "talk"), slide(2)];
  expect(shownNumber(differ, "talk", 2)).toEqual({ words: "slideStatus.shown", values: { number: "2", count: 2 } });
  expect(shownNumber(differ, "each", 2)).toEqual({ words: "slideStatus.shownBoth", values: { number: "2", handout: "1", count: 2 } });
  expect(shownNumber(differ, "each", 9)).toBeNull();
});

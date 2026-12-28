import { expect, test } from "vitest";
import type { Slide } from "../wire/Slide";
import type { Visibility } from "../wire/Visibility";
import {
  isIn,
  markOf,
  shownNumber,
  slideNumbers,
  VISIBILITIES,
} from "./visibility";

/** A slide of an id and a visibility, with nothing on it. */
const slide = (id: number, visibility: Visibility): Slide => ({
  id,
  attrs: {
    name: "",
    layout: null,
    section: null,
    subsection: null,
    background: null,
    transition: { effect: "Cut", duration: 0 },
    visibility,
  },
  elements: [],
  notes: [],
});

test("each visibility is in its outputs", () => {
  const both = (visibility: Visibility) => [
    isIn(visibility, "Talk"),
    isIn(visibility, "Handout"),
  ];
  expect(VISIBILITIES.map((one) => both(one.value))).toEqual([
    [true, true],
    [true, false],
    [false, true],
    [false, false],
  ]);
});

/** Two slides of the talk, one of the handout between them, a draft. */
const MIXED = [slide(1, "TalkOnly"), slide(2, "HandoutOnly"), slide(3, "Draft"), slide(4, "Everywhere")];

test("a slide has the same number in the talk and in the handout, and one between two others if it is only there", () => {
  expect([...slideNumbers(MIXED, "talk").entries()]).toEqual([
    [1, { talk: "1", handout: null }],
    [2, { talk: null, handout: "1.1" }],
    [3, { talk: null, handout: null }],
    [4, { talk: "2", handout: "2" }],
  ]);
  const paper = [slide(1, "HandoutOnly"), slide(2, "HandoutOnly")];
  expect(slideNumbers(paper, "talk").get(2)).toEqual({ talk: null, handout: "2" });
});

test("the talk and the handout can count their own slides", () => {
  const slides = [slide(5, "HandoutOnly"), ...MIXED];
  expect(slideNumbers(slides, "each").get(2)).toEqual({ talk: null, handout: "2" });
  expect(slideNumbers(slides, "each").get(4)).toEqual({ talk: "2", handout: "3" });
});

test("the status bar gives the talk number, and the handout number beside when it differs", () => {
  expect(shownNumber(MIXED, "talk", 1)).toEqual({ words: "slideStatus.shown", values: { number: "1", count: 2 } });
  expect(shownNumber(MIXED, "talk", 2)).toEqual({ words: "slideStatus.shownBetween", values: { number: "1.1" } });
  expect(shownNumber(MIXED, "each", 2)).toEqual({ words: "slideStatus.shownHandout", values: { number: "1", count: 2 } });
  expect(shownNumber(MIXED, "talk", 3)).toEqual({ words: "slideStatus.shownDraft", values: {} });
  const differ = [slide(1, "TalkOnly"), slide(2, "Everywhere")];
  expect(shownNumber(differ, "talk", 2)).toEqual({ words: "slideStatus.shown", values: { number: "2", count: 2 } });
  expect(shownNumber(differ, "each", 2)).toEqual({ words: "slideStatus.shownBoth", values: { number: "2", handout: "1", count: 2 } });
  expect(shownNumber(differ, "each", 9)).toBeNull();
});

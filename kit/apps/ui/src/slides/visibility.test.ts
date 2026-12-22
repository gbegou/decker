import { expect, test } from "vitest";
import type { Slide } from "../wire/Slide";
import type { Visibility } from "../wire/Visibility";
import {
  isIn,
  markOf,
  shownNumber,
  slideNumbers,
  toggledDraft,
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

test("a slide has a number in the talk and one in the handout, where it is shown", () => {
  const slides = [
    slide(1, "TalkOnly"),
    slide(2, "HandoutOnly"),
    slide(3, "Draft"),
    slide(4, "Everywhere"),
  ];
  expect([...slideNumbers(slides).entries()]).toEqual([
    [1, { talk: 1, handout: null }],
    [2, { talk: null, handout: 1 }],
    [3, { talk: null, handout: null }],
    [4, { talk: 2, handout: 2 }],
  ]);
});

test("three visibilities have a mark of their own, and the draft toggles back to everywhere", () => {
  const signs = VISIBILITIES.map((one) => markOf(one.value)?.sign ?? null);
  expect(signs).toEqual([null, "T", "H", "D"]);
  expect(toggledDraft("TalkOnly")).toBe("Draft");
  expect(toggledDraft("Draft")).toBe("Everywhere");
});

test("the status bar gives the talk number, and the handout number beside when it differs", () => {
  const slides = [
    slide(1, "TalkOnly"),
    slide(2, "HandoutOnly"),
    slide(3, "Everywhere"),
    slide(4, "Draft"),
    slide(5, "Everywhere"),
  ];
  expect(shownNumber(slides, 1)).toEqual({ words: "slideStatus.shown", values: { number: 1, count: 3 } });
  expect(shownNumber(slides, 2)).toEqual({ words: "slideStatus.shownHandout", values: { number: 1, count: 3 } });
  // The talk-only slide before it is in the talk, the handout-only one in the handout: 2 and 2.
  expect(shownNumber(slides, 3)).toEqual({ words: "slideStatus.shown", values: { number: 2, count: 3 } });
  expect(shownNumber(slides, 4)).toEqual({ words: "slideStatus.shownDraft", values: {} });
  const differ = [slide(1, "TalkOnly"), slide(2, "Everywhere")];
  expect(shownNumber(differ, 2)).toEqual({
    words: "slideStatus.shownBoth",
    values: { number: 2, handout: 1, count: 2 },
  });
  expect(shownNumber(differ, 9)).toBeNull();
});

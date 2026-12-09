import { expect, test } from "vitest";
import type { Slide } from "../wire/Slide";
import type { Visibility } from "../wire/Visibility";
import { editorNumbers, isIn, markOf, toggledDraft, VISIBILITIES } from "./visibility";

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
  const both = (visibility: Visibility) => [isIn(visibility, "Talk"), isIn(visibility, "Handout")];
  expect(VISIBILITIES.map((one) => both(one.value))).toEqual([
    [true, true],
    [true, false],
    [false, true],
    [false, false],
  ]);
});

test("the editor numbers a slide in the talk, else in the handout, and a draft not at all", () => {
  const slides = [slide(1, "TalkOnly"), slide(2, "HandoutOnly"), slide(3, "Draft"), slide(4, "Everywhere")];
  expect([...editorNumbers(slides).entries()]).toEqual([
    [1, 1],
    [2, 1],
    [3, null],
    [4, 2],
  ]);
});

test("three visibilities have a mark of their own, and the draft toggles back to everywhere", () => {
  const signs = VISIBILITIES.map((one) => markOf(one.value)?.sign ?? null);
  expect(signs).toEqual([null, "T", "H", "D"]);
  expect(toggledDraft("TalkOnly")).toBe("Draft");
  expect(toggledDraft("Draft")).toBe("Everywhere");
});

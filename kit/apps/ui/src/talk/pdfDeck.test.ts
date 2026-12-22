import { expect, test } from "vitest";
import { pageMoments } from "./deck";
import { notesBeside } from "./pdfDeck.svelte";

test("a page twice as wide as a slide holds its notes beside it", () => {
  // Beamer 4:3 with notes on a second screen: 8:3.
  expect(notesBeside({ width: 725.7, height: 272.1 })).toBe(true);
  expect(notesBeside({ width: 362.8, height: 272.1 })).toBe(false);
  expect(notesBeside({ width: 960, height: 540 })).toBe(false);
});

test("each page of a PDF is one moment", () => {
  expect(pageMoments(3)).toEqual([
    { slide: 0, click: 0 },
    { slide: 1, click: 0 },
    { slide: 2, click: 0 },
  ]);
});

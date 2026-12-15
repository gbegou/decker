import { describe, expect, it } from "vitest";
import type { Presentation } from "../wire/Presentation";
import type { SlideMisspelt } from "../wire/SlideMisspelt";
import {
  applySlideMisspellings,
  caretOf,
  holdsCaret,
  inOrder,
  indexOfPlace,
  placeOfIndex,
  segments,
  stepFrom,
  underlines,
  wave,
} from "./spelling";

const word = (element: number, start: number, end: number, paragraph = 0): SlideMisspelt => ({
  site: { type: "Element", value: { element, part: { type: "Paragraph", value: paragraph } } },
  start,
  end,
});

describe("the misspelt words kept by slide", () => {
  it("a whole report replaces them, a partial one replaces its slides, and a clean slide goes", () => {
    const first = applySlideMisspellings(new Map(), { whole: true, slides: [{ slide: 1, words: [word(5, 0, 3)] }, { slide: 2, words: [word(6, 1, 2)] }], no_dictionary: [] });
    expect([...first.keys()]).toEqual([1, 2]);
    const next = applySlideMisspellings(first, { whole: false, slides: [{ slide: 1, words: [] }], no_dictionary: [] });
    expect([...next.keys()]).toEqual([2]);
    expect(applySlideMisspellings(next, null)).toBe(next);
    expect(applySlideMisspellings(next, { whole: true, slides: [], no_dictionary: [] }).size).toBe(0);
  });
});

describe("the word the caret is in", () => {
  const caret = (offset: number) =>
    caretOf({ type: "Text", value: { from: { element: 5, part: { type: "Paragraph", value: 0 }, offset }, to: { element: 5, part: { type: "Paragraph", value: 0 }, offset } } });
  it("is not underlined, while the others are", () => {
    expect(holdsCaret(word(5, 2, 6), caret(6))).toBe(true);
    expect(holdsCaret(word(5, 2, 6), caret(7))).toBe(false);
    expect(holdsCaret(word(6, 2, 6), caret(3))).toBe(false);
    const box = { page: 0, left: 1, top: 1, right: 5, bottom: 3 };
    const squiggles = [
      { slide: 1, site: word(5, 2, 6).site, start: 2, end: 6, boxes: [box] },
      { slide: 1, site: word(5, 8, 10).site, start: 8, end: 10, boxes: [box, box] },
    ];
    expect(underlines(squiggles, caret(3))).toHaveLength(2);
    expect(underlines(squiggles, null)).toHaveLength(3);
  });
});

describe("the notes field", () => {
  it("cuts the notes at the misspelt words, leaving out the one being typed", () => {
    const value = "Start with the tnak now";
    expect(segments(value, [{ start: 15, end: 19 }], null)).toEqual([
      { text: "Start with the ", wrong: false },
      { text: "tnak", wrong: true, place: 15 },
      { text: " now", wrong: false },
    ]);
    expect(segments(value, [{ start: 15, end: 19 }], 17)).toEqual([{ text: value, wrong: false }]);
  });

  it("counts places as characters, not as UTF-16 units", () => {
    const value = "😀 tnak";
    expect(indexOfPlace(value, 2)).toBe(3);
    expect(placeOfIndex(value, 3)).toBe(2);
    expect(segments(value, [{ start: 2, end: 6 }], null).map((one) => one.text)).toEqual(["😀 ", "tnak"]);
  });

  it("draws a wave between two points", () => {
    expect(wave(0, 8, 5, 4, 1)).toBe("0,5 4,4 8,5");
  });
});

describe("the next misspelt word", () => {
  const element = (id: number) => ({ id, attrs: {}, kind: { type: "Typst", value: { source: "" } } });
  const model = {
    slides: [
      { id: 1, elements: [element(5), element(6)] },
      { id: 2, elements: [element(7)] },
    ],
  } as unknown as Presentation;
  const words = new Map([
    [1, [word(6, 0, 2), word(5, 4, 6), word(5, 0, 2, 1)]],
    [2, [word(7, 3, 5), { site: { type: "Notes" as const, value: { slide: 2 } }, start: 0, end: 2 }]],
  ]);

  it("lists the words in reading order, the notes last", () => {
    const order = inOrder(words, model).map((found) => [found.slide, found.site.type === "Element" ? found.site.value.element : 0, found.start]);
    expect(order).toEqual([[1, 5, 4], [1, 5, 0], [1, 6, 0], [2, 7, 3], [2, 0, 0]]);
  });

  it("goes forward and back from the caret, round the ends", () => {
    const list = inOrder(words, model);
    const at = (element: number, offset: number, slide = 1) => ({
      slide,
      position: { element, part: { type: "Paragraph" as const, value: 0 }, offset },
    });
    expect(stepFrom(list, at(5, 4), true, model)).toMatchObject({ slide: 1, start: 0, site: { value: { element: 5, part: { value: 1 } } } });
    expect(stepFrom(list, at(7, 3, 2), true, model)).toMatchObject({ slide: 2, site: { type: "Notes" } });
    expect(stepFrom(list, at(7, 3, 2), true, model)?.slide).toBe(2);
    expect(stepFrom(list, { slide: 2, position: { element: 7, part: { type: "Paragraph", value: 0 }, offset: 9 } }, true, model)).toMatchObject({ site: { type: "Notes" } });
    expect(stepFrom(list, at(5, 0), false, model)).toMatchObject({ site: { type: "Notes" } });
    expect(stepFrom([], null, true, model)).toBeNull();
  });
});

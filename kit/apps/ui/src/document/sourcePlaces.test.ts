import { expect, test } from "vitest";
import type { SourcePlace } from "../wire/SourcePlace";
import { difference, placeAt, placeOf, thingOfDocument, thingOfSlides, fileOf } from "./sourcePlaces";

const place = (slide: number, element: number | null, start: number, end: number) =>
  ({ block: null, slide, element, start, end }) as unknown as SourcePlace;
const places = [place(1, null, 0, 100), place(1, 7, 20, 50), place(1, 8, 52, 90), place(2, null, 110, 200)];
const slide = (id: number) => id as unknown as NonNullable<SourcePlace["slide"]>;

test("the innermost thing around a place of the text is the one clicked", () => {
  expect(placeAt(places, 30)).toBe(places[1]);
  expect(placeAt(places, 5)).toBe(places[0]);
  expect(placeAt(places, 105)).toBeNull();
});

test("an element that is not in the text is shown by its slide", () => {
  const chosen = (elements: number[]) => ({ type: "Elements", value: { container: { type: "Slide", value: 1 }, elements } }) as never;
  expect(placeOf(places, thingOfSlides(chosen([8]), slide(1)))).toBe(places[2]);
  expect(placeOf(places, thingOfSlides(chosen([]), slide(1)))).toBe(places[0]);
  expect(placeOf(places, thingOfSlides(chosen([99]), slide(1)))).toBe(places[0]);
  expect(placeOf(places, thingOfSlides(chosen([]), slide(9)))).toBeNull();
  expect(thingOfDocument({ type: "Nothing" })).toBeNull();
});

test("only what differs between two texts is replaced", () => {
  expect(difference("same", "same")).toBeNull();
  expect(difference("one two three", "one 2 three")).toEqual({ from: 4, to: 7, insert: "2" });
  // What both start with is not counted again at the end.
  expect(difference("aa", "aaa")).toEqual({ from: 2, to: 2, insert: "a" });
  expect(difference("", "new")).toEqual({ from: 0, to: 0, insert: "new" });
});

test("a block says which file it is kept in, the main one beside the chapters", () => {
  const block = (id: number, start: number, end: number) => ({ block: id, slide: null, element: null, start, end });
  const view = {
    places: [block(1, 0, 5), block(2, 20, 30), block(3, 40, 45)],
    files: [{ file: "document.md", start: 0, end: 50 }, { file: "chapters/tank.md", start: 20, end: 30 }],
  };
  const file = (id: number) => fileOf(view, { block: id, slide: null, element: null });
  expect([file(1), file(2), file(3), file(9)]).toEqual(["document.md", "chapters/tank.md", "document.md", "document.md"]);
  expect(fileOf({ ...view, files: [] }, block(2, 0, 0))).toBeNull();
});

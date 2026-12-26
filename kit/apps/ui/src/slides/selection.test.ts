import { expect, test } from "vitest";
import type { ElementFrame } from "../wire/ElementFrame";
import type { SlideSelection } from "../wire/SlideSelection";
import { afterBand, afterClick, afterSorterClick, chosenElements, designOf, editedElement, nextElement, oneChosen, sameContainer } from "./selection";

const slide = { type: "Slide" as const, value: 7 };

const on = (elements: number[]): SlideSelection => ({
  type: "Elements",
  value: { container: { type: "Slide", value: 7 }, elements },
});

test("a click chooses the element alone; shift adds it or takes it out", () => {
  expect(afterClick(on([1]), slide, 2, false)).toEqual(on([2]));
  expect(afterClick(on([1]), slide, 2, true)).toEqual(on([1, 2]));
  expect(afterClick(on([1, 2]), slide, 1, true)).toEqual(on([2]));
  expect(afterClick(on([1, 2]), slide, null, false)).toEqual(on([]));
  expect(afterClick(on([1, 2]), slide, null, true)).toEqual(on([1, 2]));
});

test("a rubber band chooses what it touched; with shift it adds that to what was chosen", () => {
  expect(afterBand(on([1]), slide, [2, 3], false)).toEqual(on([2, 3]));
  expect(afterBand(on([1, 2]), slide, [2, 3], true)).toEqual(on([1, 2, 3]));
  expect(afterBand(null, slide, [], true)).toEqual(on([]));
});

test("a click in the sorter chooses the slide; with shift it adds it, and the last one stays", () => {
  expect(afterSorterClick(on([1]), 3, false)).toEqual({ type: "Slides", value: [3] });
  expect(afterSorterClick({ type: "Slides", value: [3] }, 4, true)).toEqual({ type: "Slides", value: [3, 4] });
  expect(afterSorterClick({ type: "Slides", value: [3, 4] }, 3, true)).toEqual({ type: "Slides", value: [4] });
  expect(afterSorterClick({ type: "Slides", value: [3] }, 3, true)).toEqual({ type: "Slides", value: [3] });
});

test("the elements of a selection, and the one whose text is edited", () => {
  const caret = { element: 5, part: { type: "Paragraph" as const, value: 0 }, offset: 2 };
  const text: SlideSelection = { type: "Text", value: { from: caret, to: caret } };
  expect(chosenElements(text)).toEqual([5]);
  expect(editedElement(text)).toBe(5);
  expect(editedElement(on([5]))).toBeNull();
  expect(chosenElements({ type: "Slides", value: [1] })).toEqual([]);
});

test("tab goes round the elements of the slide", () => {
  expect(nextElement([1, 2, 3], null, false)).toBe(1);
  expect(nextElement([1, 2, 3], null, true)).toBe(3);
  expect(nextElement([1, 2, 3], 3, false)).toBe(1);
  expect(nextElement([1, 2, 3], 1, true)).toBe(3);
  expect(nextElement([], null, false)).toBeNull();
});

test("a layout or a theme is being edited when the selection is in it", () => {
  const layout = { type: "Layout" as const, value: "Title" };
  expect(designOf({ type: "Elements", value: { container: layout, elements: [3] } })).toEqual(layout);
  expect(designOf(on([1]))).toBeNull();
  expect(designOf(null)).toBeNull();
  expect(sameContainer(layout, { type: "Layout", value: "Title" })).toBe(true);
  expect(sameContainer(layout, { type: "Theme", value: "Title" })).toBe(false);
  expect(afterClick(null, layout, 4, false)).toEqual({ type: "Elements", value: { container: layout, elements: [4] } });
});

test("a box left inside a group is selected there; in a layout, its group is", () => {
  const frames = [{ element: 9, group: null }, { element: 1, group: 9 }] as unknown as ElementFrame[];
  const slide = { type: "Slide", value: 3 } as const;
  const layout = { type: "Layout", value: "Title" } as const;
  expect(oneChosen(frames, slide, 9)).toEqual({ type: "Elements", value: { container: slide, elements: [9] } });
  expect(oneChosen(frames, slide, 1)).toEqual({ type: "Elements", value: { container: { type: "Group", value: 9 }, elements: [1] } });
  expect(oneChosen(frames, layout, 1)).toEqual({ type: "Elements", value: { container: layout, elements: [9] } });
});

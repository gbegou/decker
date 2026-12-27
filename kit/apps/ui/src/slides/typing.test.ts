import { expect, test } from "vitest";
import type { Pressed } from "../commands/shortcut";
import { textOf } from "../document/plain";
import type { Element } from "../wire/Element";
import type { Text } from "../wire/Text";
import { enteredBy, leavesText, nextPress, placesOf, startOfTyping, typable, typingInputOf } from "./typing";

const press = (key: string, held: Partial<Pressed> = {}): Pressed => ({
  key,
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ...held,
});

/** A text box of paragraphs, as the model has it. */
function textBox(...paragraphs: Text[]): Element {
  const body = {
    paragraphs: paragraphs.map((text) => ({ text, align: null, bullet: null, numbers: null, start: null, mark: null, rtl: null, space_before: null, space_after: null, line_spacing: null, size: null, font: null, click: null })),
    align: null,
    shrink: false,
    no_wrap: false,
    not_bold: false,
  };
  return { id: 7, kind: { type: "Text", value: { placeholder: null, body, fill: null, stroke: null } } } as unknown as Element;
}

test("the keys of a text are named as on the pages of a document; letters and Escape are not", () => {
  expect(typingInputOf(press("ArrowLeft", { shiftKey: true }), false)).toEqual({
    type: "Key",
    value: { key: "Left", extend: true, word: false },
  });
  expect(typingInputOf(press("Backspace", { altKey: true }), true)).toEqual({
    type: "Key",
    value: { key: "Backspace", extend: false, word: true },
  });
  expect(typingInputOf(press("Enter"), false)).toEqual({ type: "Key", value: { key: "Enter", extend: false, word: false } });
  expect(typingInputOf(press("a"), false)).toBeNull();
  expect(typingInputOf(press("Escape"), false)).toBeNull();
  expect(leavesText(press("Escape"))).toBe(true);
  expect(leavesText(press("Enter"))).toBe(false);
});

test("a formula is one place, and a letter outside the first plane of Unicode is one too", () => {
  const formula = { kind: { type: "Math", value: { source: "x^2" } }, revision: null, comments: [] } as never;
  expect(placesOf([...textOf("a 𝛼 "), formula])).toBe(5);
  expect(placesOf([])).toBe(0);
});

test("typing starts at the end of the last paragraph of a box, or of the first cell of a table", () => {
  expect(startOfTyping(textBox(textOf("Deep"), textOf("water")))).toEqual({
    element: 7,
    part: { type: "Paragraph", value: 1 },
    offset: 5,
  });
  expect(startOfTyping(textBox())).toEqual({ element: 7, part: { type: "Paragraph", value: 0 }, offset: 0 });
  const table = { id: 3, kind: { type: "Table", value: { table: { rows: [[textOf("Depth"), []]] } } } } as unknown as Element;
  expect(startOfTyping(table)).toEqual({ element: 3, part: { type: "Cell", value: { row: 0, column: 0 } }, offset: 5 });
  const picture = { id: 4, kind: { type: "Picture", value: { picture: { caption: textOf("A tank") } } } } as unknown as Element;
  expect(startOfTyping(picture)).toEqual({ element: 4, part: { type: "Caption" }, offset: 6 });
  const formula = { id: 5, kind: { type: "Formula", value: {} } } as unknown as Element;
  expect(startOfTyping(formula)).toBeNull();
  expect([typable(textBox()), typable(table), typable(picture), typable(formula), typable(null)]).toEqual([true, true, true, false, false]);
});

test("Enter on a group types in the first element inside it that has a text, not in a bare shape", () => {
  const formula = { id: 5, kind: { type: "Formula", value: {} } } as unknown as Element;
  const bare = { id: 6, kind: { type: "Shape", value: { body: { paragraphs: [] } } } } as unknown as Element;
  const inner = { id: 8, kind: { type: "Group", value: { elements: [formula, textBox()] } } } as unknown as Element;
  const group = { id: 9, kind: { type: "Group", value: { elements: [bare, formula, inner] } } } as unknown as Element;
  expect(enteredBy(group)?.id).toBe(7);
  expect(enteredBy(formula)).toBeNull();
  expect(enteredBy(textBox())?.id).toBe(7);
});

test("presses quick and near one another count as a double and a triple click", () => {
  const first = nextPress(null, 1000, 10, 10);
  expect(first.count).toBe(1);
  const second = nextPress(first, 1200, 11, 10);
  expect(second.count).toBe(2);
  const third = nextPress(second, 1300, 11, 10);
  expect(third.count).toBe(3);
  expect(nextPress(third, 1400, 11, 10).count).toBe(1);
  expect(nextPress(first, 2000, 10, 10).count).toBe(1);
  expect(nextPress(first, 1100, 40, 10).count).toBe(1);
});

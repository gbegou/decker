import type { ShapeKind } from "../wire/ShapeKind";
import type { SlideShape } from "../wire/SlideShape";
import { expect, test } from "vitest";
import { colorOf, decimalOf, hexOf } from "../document/fields";
import { en } from "../words/en";
import { FORMULA, PARAGRAPHS, paragraphChanges, paragraphOf, PICTURE, PLACE, SHAPE, shapeChanged, shapeFields, type PlacedAttrs, slideChanges, slideFields, TABLE, TEXT_BOX, TRANSITION, TYPST } from "./fields";

test("every field of the panels of slides has its words", () => {
  for (const group of [...PLACE, ...TEXT_BOX, ...SHAPE, ...PICTURE, ...TABLE, ...FORMULA, ...TYPST, ...PARAGRAPHS, slideFields([]), slideFields(["short"]), ...TRANSITION]) {
    expect(en[group.title]).toBeDefined();
    for (const field of group.fields) {
      expect(en[field.words], field.path).toBeDefined();
      if (field.kind === "choice") for (const choice of field.choices) expect(en[choice.words]).toBeDefined();
    }
  }
});

test("a color goes to the form of a color field and back", () => {
  expect(hexOf({ red: 11, green: 110, blue: 153 })).toBe("#0b6e99");
  expect(colorOf("#0B6E99")).toEqual({ red: 11, green: 110, blue: 153 });
  expect(colorOf("blue")).toBeNull();
});

test("a decimal field keeps to its bounds, and an empty one is null only where that is allowed", () => {
  expect(decimalOf("12.345", {})).toBe(12.35);
  expect(decimalOf("-5", { min: 0 })).toBe(0);
  expect(decimalOf("", { nullable: true })).toBeNull();
  expect(decimalOf("", {})).toBeUndefined();
  expect(decimalOf("abc", {})).toBeUndefined();
});

test("a slide's changed attributes become the changes the session takes", () => {
  const before: PlacedAttrs = {
    name: "",
    layout: null,
    section: null,
    subsection: null,
    background: null,
    transition: { effect: "Cut", duration: 0.5 },
    only: [],
    place: "both",
  };
  const after = { ...before, place: "talk" as const, transition: { effect: "Fade" as const, duration: 0.5 } };
  expect(slideChanges(before, after)).toEqual([
    { type: "Transition", value: { effect: "Fade", duration: 0.5 } },
    { type: "Only", value: ["talk"] },
  ]);
  expect(slideChanges(before, before)).toEqual([]);
});

test("a paragraph's changed options become changes of paragraphs", () => {
  const before = { text: [], align: null, bullet: null, numbers: null, start: null, mark: null, rtl: null, space_before: null, space_after: null, line_spacing: null, size: null, font: null, click: null };
  expect(paragraphChanges(before, { ...before, bullet: 0, size: 20 })).toEqual([
    { type: "Bullet", value: 0 },
    { type: "Size", value: 20 },
  ]);
});

test("the options of a paragraph are those of the caret's, or of the first selected", () => {
  const at = (value: number) => ({ element: 1, part: { type: "Paragraph", value }, offset: 0 });
  const text = (from: number, to: number) => ({ type: "Text", value: { from: at(from), to: at(to) } }) as never;
  expect([paragraphOf(text(2, 2)), paragraphOf(text(3, 1)), paragraphOf({ type: "Nothing" })]).toEqual([2, 1, 0]);
});

/** A shape of a kind, plain. */
const shape = (kind: ShapeKind, closed = false): SlideShape => ({
  kind,
  closed,
  fill: null,
  stroke: null,
  body: { paragraphs: [], align: null, shrink: false, no_wrap: false, not_bold: false },
  flip: false,
  reverse: false,
  path: [],
  heads: "none",
  area: null,
});

test("only a line that is open asks where its arrowheads are", () => {
const choices = (of: SlideShape) => {
    const field = shapeFields(of)
      .flatMap((group) => group.fields)
      .find((one) => one.path === "heads");
    return field?.kind === "choice" ? field.choices.map((choice) => choice.value) : null;
  };
  expect(choices(shape("Rectangle"))).toBeNull();
  expect(choices(shape("Path", true))).toBeNull();
  expect(choices(shape("Path"))).toEqual(["none", "end", "start", "both"]);
  expect(choices(shape("Arrow"))).toEqual(["none", "both"]);
});

test("a shape of another kind has its text where that kind has it", () => {
  const ellipse = shapeChanged(shape("Rectangle"), shape("Ellipse"));
  expect(ellipse.area?.width).toBeCloseTo(0.707, 3);
  expect(shapeChanged(ellipse, { ...ellipse, kind: "Rectangle" }).area).toBeNull();
  expect(shapeChanged(ellipse, { ...ellipse, flip: true }).area).toEqual(ellipse.area);
});

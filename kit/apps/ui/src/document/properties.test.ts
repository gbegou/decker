import { expect, test } from "vitest";
import type { Shown } from "../wire/Shown";
import { propertiesOf } from "./properties";

/** What the session describes of a caret in a part of block 1, in a block of a shape. */
function caret(part: unknown, shape: Shown["shape"]): Shown {
  const at = { block: 1, part, offset: 0 } as never;
  return {
    selection: { type: "Text", value: { anchor: at, focus: at } },
    caret: null,
    boxes: [],
    style: {} as Shown["style"],
    shape,
    atom: null,
  } as unknown as Shown;
}

test("what has properties is named, ordinary text is not", () => {
  expect(propertiesOf(null)).toBeNull();
  expect(propertiesOf(caret({ type: "Body" }, { type: "Paragraph" }))).toBeNull();
  expect(propertiesOf(caret({ type: "Body" }, { type: "Heading", value: 2 }))).toBe("inspector.heading");
  expect(propertiesOf(caret({ type: "Body" }, { type: "Item", value: { ordered: false } }))).toBe("inspector.item");
  expect(propertiesOf(caret({ type: "Body" }, { type: "Theorem", value: "lemma" }))).toBe("shape.lemma");
  expect(propertiesOf(caret({ type: "Body" }, { type: "Theorem", value: "solution" }))).toBe("shape.solution");
  expect(propertiesOf(caret({ type: "Body" }, { type: "Theorem", value: "postulate" }))).toBe("inspector.title");
  expect(propertiesOf(caret({ type: "Cell", value: { row: 0, column: 1 } }, null))).toBe("inspector.table");
  const formula = { ...caret({ type: "Body" }, null), atom: { type: "Math", value: { source: "x" } } } as unknown as Shown;
  expect(propertiesOf(formula)).toBe("inspector.formula");
  const block = { ...caret({ type: "Body" }, null), selection: { type: "Block", value: 3 } } as unknown as Shown;
  expect(propertiesOf(block)).toBe("inspector.title");
});

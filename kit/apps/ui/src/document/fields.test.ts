import { expect, test } from "vitest";
import { en } from "../words/en";
import { LAYOUT, valueAt, withValue } from "./fields";

test("a value is read and replaced at a path, and the object given is left as it was", () => {
  const layout = { text: { justify: true, size: "10pt" }, page: { columns: 1 } };
  expect(valueAt(layout, "text.size")).toBe("10pt");
  expect(valueAt(layout, "text.nothing.here")).toBeUndefined();

  const changed = withValue(layout, "page.columns", 2);
  expect(changed.page.columns).toBe(2);
  expect(changed.text).toEqual(layout.text);
  expect(layout.page.columns).toBe(1);
});

test("every field of the layout panel has its words", () => {
  for (const group of LAYOUT) {
    expect(en[group.title]).toBeDefined();
    for (const field of group.fields) expect(en[field.words], field.path).toBeDefined();
  }
});

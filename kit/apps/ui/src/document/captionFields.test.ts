import { expect, test } from "vitest";
import { changedKinds, kindField, withKind, withoutKind } from "./captionFields";
import type { Layout } from "../wire/Layout";

/** The part of a layout that these options are in. */
const layout = (captions: object, references: object = {}) =>
  ({ captions: { kinds: captions }, references: { kinds: references } }) as unknown as Layout;

test("a kind shown in the panel and left alone is not written in the layout", () => {
  const before = layout({});
  const shown = withKind(before, "table");
  expect(shown.captions.kinds.table?.label).toBe("auto");
  expect(withoutKind(shown, before, "table")).toEqual(before);
});

test("a kind that says something is kept and marked", () => {
  const before = layout({});
  const shown = withKind(before, "table");
  Object.assign(shown.captions.kinds.table ?? {}, { position: "above" });
  const after = withoutKind(shown, before, "table");
  expect(after.captions.kinds.table).toMatchObject({ position: "above", size: 0 });
  expect(after.references.kinds.table).toBeUndefined();
  expect([...changedKinds(after)]).toEqual(["table"]);
});

test("the path of an option of a kind leads to its field", () => {
  expect(kindField("captions.kinds.table.separator")).toMatchObject({ kind: "table", field: { path: "captions.kinds.table.separator" } });
  expect(kindField("captions.separator")).toBeNull();
});

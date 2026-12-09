import { expect, test } from "vitest";
import { textOf } from "../document/plain";
import type { Text } from "../wire/Text";
import { notesPlain, notesText } from "./text";

const BOLD = { ...(textOf("x")[0]!.kind as { value: { style: object } }).value.style, bold: true };

/** A text: "Deep " plain, then "water" bold. */
const styled: Text = [
  ...textOf("Deep "),
  { kind: { type: "Run", value: { text: "water", style: BOLD as never } }, revision: null, comments: [] },
];

test("notes go to a plain field and back, line breaks as line feeds", () => {
  const notes = notesText("First\nSecond");
  expect(notes.map((inline) => inline.kind.type)).toEqual(["Run", "LineBreak", "Run"]);
  expect(notesPlain(notes)).toBe("First\nSecond");
  expect(notesPlain(styled)).toBeNull();
});

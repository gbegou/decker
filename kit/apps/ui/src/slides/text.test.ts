import { expect, test } from "vitest";
import { textOf } from "../document/plain";
import type { Text } from "../wire/Text";
import { ATOM, notesPlain, notesText, plainLines, styleAt, textEdit } from "./text";

const BOLD = { ...(textOf("x")[0]!.kind as { value: { style: object } }).value.style, bold: true };

/** A text: "Deep " plain, "water" bold, then a formula. */
const styled: Text = [
  ...textOf("Deep "),
  { kind: { type: "Run", value: { text: "water", style: BOLD as never } }, revision: null, comments: [] },
  { kind: { type: "Math", value: { source: "x" } } as never, revision: null, comments: [] },
];

test("a body shows as one line a paragraph, an atom as one sign, an empty box as one empty line", () => {
  const paragraph = (text: Text) => ({ text, align: "Left" as const, bullet: null, size: null, font: null });
  expect(plainLines({ paragraphs: [paragraph(styled), paragraph([])], align: "Top", shrink: false })).toEqual([
    `Deep water${ATOM}`,
    "",
  ]);
  expect(plainLines({ paragraphs: [], align: "Top", shrink: false })).toEqual([""]);
});

test("typing in a line is one edit at a caret", () => {
  expect(textEdit(["Deep water"], ["Deep cold water"])).toEqual({
    from: { paragraph: 0, offset: 5 },
    to: { paragraph: 0, offset: 5 },
    lines: ["cold "],
  });
  expect(textEdit(["same"], ["same"])).toBeNull();
});

test("deleting across lines is an edit from one paragraph to another", () => {
  expect(textEdit(["one", "two"], ["onwo"])).toEqual({
    from: { paragraph: 0, offset: 2 },
    to: { paragraph: 1, offset: 1 },
    lines: [""],
  });
});

test("enter in the middle of a line makes the edit two lines", () => {
  expect(textEdit(["onetwo"], ["one", "two"])).toEqual({
    from: { paragraph: 0, offset: 3 },
    to: { paragraph: 0, offset: 3 },
    lines: ["", ""],
  });
});

test("offsets count characters as the session does, not the units of JavaScript", () => {
  expect(textEdit(["𝛼b"], ["𝛼xb"])?.from).toEqual({ paragraph: 0, offset: 1 });
});

test("letters typed take the style of the letter before them", () => {
  expect(styleAt(styled, 7)).toMatchObject({ bold: true });
  expect(styleAt(styled, 3)).toMatchObject({ bold: false });
  expect(styleAt(styled, 0)).toMatchObject({ bold: false });
});

test("notes go to a plain field and back, line breaks as line feeds", () => {
  const notes = notesText("First\nSecond");
  expect(notes.map((inline) => inline.kind.type)).toEqual(["Run", "LineBreak", "Run"]);
  expect(notesPlain(notes)).toBe("First\nSecond");
  expect(notesPlain(styled)).toBeNull();
});

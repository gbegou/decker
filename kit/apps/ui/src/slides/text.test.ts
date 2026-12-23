import { expect, test } from "vitest";
import { PLAIN, textOf } from "../document/plain";
import type { Text } from "../wire/Text";
import { notesEdited, notesShown, placeInField } from "./text";

const BOLD = { ...PLAIN, bold: true };
const piece = (kind: Text[number]["kind"]): Text[number] => ({ kind, revision: null, comments: [] });

/** Notes: "Deep " plain, "water" bold, " has " plain, a formula, a line break, "End". */
const notes: Text = [
  ...textOf("Deep "),
  piece({ type: "Run", value: { text: "water", style: BOLD } }),
  ...textOf(" has "),
  piece({ type: "Math", value: { source: "k h > 1" } }),
  piece({ type: "LineBreak" }),
  ...textOf("End"),
];

test("notes are shown as they are written, and plain lines come back as typed", () => {
  expect(notesShown(notes)).toBe("Deep water has $k h > 1$\nEnd");
  const typed = notesEdited([], "First\nSecond");
  expect(typed.map((inline) => inline.kind.type)).toEqual(["Run", "LineBreak", "Run"]);
  expect(notesShown(typed)).toBe("First\nSecond");
});

test("a change keeps the styles and the formulas around it", () => {
  expect(notesEdited(notes, notesShown(notes))).toEqual(notes);
  const after = notesEdited(notes, "Deep water has $k h > 1$\nThe End");
  expect(after.slice(0, 5)).toEqual(notes.slice(0, 5));
  const inBold = notesEdited(notes, "Deep waters has $k h > 1$\nEnd");
  expect(inBold[1]).toEqual(piece({ type: "Run", value: { text: "waters", style: BOLD } }));
});

test("a formula is changed inside its dollars, and undone without them", () => {
  const changed = notesEdited(notes, "Deep water has $k h > 2$\nEnd");
  expect(changed[3]).toEqual(piece({ type: "Math", value: { source: "k h > 2" } }));
  const cut = notesEdited(notes, "Deep water has $k h > 1\nEnd");
  expect(cut.map((inline) => inline.kind.type)).toEqual(["Run", "Run", "Run", "LineBreak", "Run"]);
});

test("formulas and citations typed become what they are, money does not", () => {
  const typed = notesEdited([], "See $x^2$ and [@airy; @stokes], from $5 to $6 or $5$");
  expect(typed.map((inline) => inline.kind.type)).toEqual(["Run", "Math", "Run", "Citation", "Run"]);
  expect(notesShown(typed)).toBe("See $x^2$ and [@airy; @stokes], from $5 to $6 or $5$");
});

test("a place of the notes counts a formula as one, the field as it is written", () => {
  expect(placeInField(notes, 3)).toBe(3);
  // "End" starts at 17 in the text: 15 characters, the formula, the line break.
  expect(placeInField(notes, 17)).toBe("Deep water has $k h > 1$\n".length);
});

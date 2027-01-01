import { expect, test } from "vitest";
import { textOf } from "../document/plain";
import type { Text } from "../wire/Text";
import { noteParagraphs } from "./notes";

/** An inline element of a text, with no revision and no comment. */
const inline = (kind: Text[number]["kind"]): Text[number] => ({ kind, revision: null, comments: [] });

test("notes are paragraphs of pieces: styles kept, a formula as its source, a citation as its keys", () => {
  const style = { bold: true, italic: false, underline: false, strike: false, small_caps: false, code: false };
  const full = { ...style, script: "Normal" as const, color: null, highlight: null, named: null, link: null, language: null };
  const bold = inline({ type: "Run", value: { text: "Pause.", style: full } });
  const notes: Text = [
    ...textOf("Start with "),
    inline({ type: "Math", value: { source: "x^2" } }),
    inline({ type: "LineBreak" }),
    bold,
    inline({ type: "Citation", value: { items: [{ key: "knuth", prefix: "", locator: "" }], form: "Parenthetical" } }),
  ];
  const paragraphs = noteParagraphs(notes);
  expect(paragraphs.map((paragraph) => paragraph.map((piece) => piece.text))).toEqual([
    ["Start with ", "x^2"],
    ["Pause.", "[@knuth]"],
  ]);
  expect(paragraphs[0]?.[1]?.code).toBe(true);
  expect(paragraphs[1]?.[0]?.bold).toBe(true);
  expect(noteParagraphs([])).toEqual([]);
});

test("an empty line between two paragraphs is a paragraph with nothing in it, which the window draws as a space", () => {
  const broken = inline({ type: "LineBreak" });
  const words = (notes: Text) => noteParagraphs(notes).map((paragraph) => paragraph.map((piece) => piece.text).join(""));
  expect(words([...textOf("One"), broken, broken, ...textOf("Two"), broken, ...textOf("Three")])).toEqual(["One", "", "Two", "Three"]);
});

import { expect, test } from "vitest";
import { OTHER_WORDS } from "./otherWords";
import { matching, otherWord, score } from "./search";

const names = ["Save", "Export as PDF…", "Select all", "Strikethrough", "Undo"];
const found = (typed: string) => matching(names.map((name) => ({ name })), typed).map((item) => item.name);

test("nothing typed gives everything, in order", () => {
  expect(found("")).toEqual(names);
});

test("a name that starts with what was typed comes first", () => {
  expect(found("s")).toEqual(["Save", "Select all", "Strikethrough", "Export as PDF…"]);
});

test("the start of a later word counts before scattered letters", () => {
  expect(found("pd")).toEqual(["Export as PDF…"]);
  expect(found("al")).toEqual(["Select all"]);
});

test("letters in order are enough, case and spaces aside", () => {
  expect(found("expdf")).toEqual(["Export as PDF…"]);
  expect(found("Sel A")).toEqual(["Select all"]);
  expect(score("Undo", "od")).toBeNull();
});

test("a name typed whole comes before a longer one that starts like it", () => {
  const all = ["Table of contents", "Table…", "Add a table row"].map((name) => ({ name }));
  expect(matching(all, "table").map((item) => item.name)).toEqual(["Table…", "Table of contents", "Add a table row"]);
  expect(matching(all, "table r").map((item) => item.name)).toEqual(["Add a table row"]);
});

test("another word for a command finds it, after the names that have the word", () => {
  const all = [
    { name: "Document and layout", also: ["title", "author", "margins"] },
    { name: "Select the title" },
    { name: "Text in italics, here" },
  ];
  expect(matching(all, "title").map((item) => item.name)).toEqual(["Select the title", "Document and layout", "Text in italics, here"]);
  expect(matching(all, "marg").map((item) => item.name)).toEqual(["Document and layout"]);
  expect(otherWord(all[0]!, "Marg")).toBe("margins");
  expect(otherWord(all[0]!, "")).toBeUndefined();
});

test("what people type for things decker names otherwise finds something", () => {
  const all = Object.values(OTHER_WORDS).flat();
  for (const typed of ["title", "author", "margin", "font size", "print", "picture", "image", "math", "theorem", "align", "delete"]) {
    expect(all.some((word) => word.startsWith(typed)), typed).toBe(true);
  }
});

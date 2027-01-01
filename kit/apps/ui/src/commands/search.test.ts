import { expect, test } from "vitest";
import { LAYOUT } from "../document/fields";
import { DOCUMENT_FIELDS, FIRST_FOR, OTHER_WORDS } from "./otherWords";
import { foundBy, matching, otherWord, score } from "./search";

const names = ["Save", "Export as PDF…", "Select all", "Strikethrough", "Undo"];
const found = (typed: string) => matching(names.map((name) => ({ name })), typed).map((item) => item.name);

test("nothing typed gives everything, in order", () => {
  expect(found("")).toEqual(names);
});

test("a name that starts with what was typed comes first", () => {
  expect(found("s")).toEqual(["Save", "Select all", "Strikethrough", "Export as PDF…"]);
});

test("a place is found by its words and its number, never by scattered letters", () => {
  const slides = ["Slide 1: Waves in a tank", "Slide 12.1: Setup"].map((name) => ({ name, isWhole: true }));
  const names = (typed: string) => matching(slides, typed).map((item) => item.name);
  expect([names("tank"), names("12"), names("wvs")]).toEqual([[slides[0]?.name], [slides[1]?.name], []]);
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
  const notations = ["Notation library", "New notation…", "Notations"].map((name) => ({ name }));
  expect(matching(notations, "notation").map((item) => item.name)).toEqual(["Notations", "Notation library", "New notation…"]);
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
  for (const typed of ["title", "author", "margin", "font size", "print", "handout", "answer key", "interface language", "picture", "image", "math", "theorem", "align", "delete"]) {
    expect(all.some((word) => word.startsWith(typed)), typed).toBe(true);
  }
});

test("a command is found by another word only when its own name does not answer", () => {
  const item = { name: "Document and layout", also: ["margins", "layout of pages"] };
  expect(foundBy(item, "marg")).toBe("margins");
  expect(foundBy(item, "layout")).toBeUndefined();
  expect(foundBy(item, "")).toBeUndefined();
  expect(foundBy(item, "zzz")).toBeUndefined();
});

test("each word of the panel Document and layout names a field of it", () => {
  const paths = LAYOUT.flatMap((group) => group.fields.map((field) => field.path));
  for (const [word, field] of Object.entries(DOCUMENT_FIELDS)) if (field.includes(".")) expect(paths, word).toContain(field);
});

test("another word typed whole comes before one that starts like it", () => {
  const items = [
    { name: "Settings…", also: ["author name"] },
    { name: "Document and layout", also: ["author"] },
  ];
  expect(matching(items, "author").map((item) => item.name)).toEqual(["Document and layout", "Settings…"]);
  expect(matching(items, "auth").map((item) => item.name)).toEqual(["Settings…", "Document and layout"]);
});

test("the words of the captions and of the base layout give the panel that has them first", () => {
  const all = ([["toggleInspector", "Properties"], ["insertFigureList", "List of captions"], ["editLayouts", "Base layouts"], ["toggleDocument", "Document and layout"]] as const).map(
    ([id, name]) => ({ name, also: OTHER_WORDS[id], first: FIRST_FOR[id] }),
  );
  for (const [typed, field] of [["caption", "captions.label"], ["separator", "captions.separator"], ["Fig. 1", "captions.label"], ["base layout", "base"]] as const) {
    const first = matching(all, typed)[0];
    expect(first?.name, typed).toBe("Document and layout");
    // It opens on the field the word is about.
    expect(DOCUMENT_FIELDS[foundBy(first!, typed) ?? ""], typed).toBe(field);
  }
});

test("picture, image and photo give Figure first, then the picture library", () => {
  const all = ([["insertLibraryPicture", "Picture from library…"], ["insertFigureList", "List of figures"], ["insertFigure", "Figure…"], ["cut", "Cut"]] as const).map(
    ([id, name]) => ({ name, also: OTHER_WORDS[id], first: FIRST_FOR[id] }),
  );
  for (const typed of ["picture", "pic", "image", "photo"]) {
    expect(matching(all, typed).slice(0, 2).map((item) => item.name), typed).toEqual(["Figure…", "Picture from library…"]);
  }
  expect(matching(all, "pictures")[0]?.name).toBe("Figure…");
  expect(foundBy(all[2]!, "picture")).toBe("picture");
  // Two letters are not a word yet, and the library is still found by the rest of its name.
  expect(matching(all, "pi")[0]?.name).toBe("Picture from library…");
  expect(matching(all, "picture from")[0]?.name).toBe("Picture from library…");
});

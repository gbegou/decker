import { expect, test } from "vitest";
import { editionHint, editionId, editionName, newEdition, tagsOf } from "./editions.svelte";

test("the id of an edition comes from its name, and no two are the same", () => {
  expect(editionId("Copie de l’élève", [])).toBe("copie-de-l-eleve");
  expect(editionId("Key", ["key", "key-2"])).toBe("key-3");
  expect(editionId("All", [])).toBe("all-2");
  expect(editionId("!", [])).toBe("edition");
});

test("tags are the words of a field, each once", () => {
  expect(tagsOf(" teacher, internal  teacher ")).toEqual(["teacher", "internal"]);
  expect(tagsOf("")).toEqual([]);
});

test("an edition without a name is called by its id", () => {
  expect(editionName(newEdition("key"))).toBe("key");
});

test("an edition nobody made is called by the words of its id", () => {
  expect(["", "questions", "booklet", "all"].map((id) => editionName(newEdition(id)))).toEqual(["Without tagged blocks", "Questions", "Answer booklet", "Everything"]);
  expect(["talk", "handout", "all"].map((id) => editionName(newEdition(id), true))).toEqual(["Talk", "Handout", "Every slide"]);
});

test("the hint of an answer booklet says that it has the spaces alone", () => {
  expect(editionHint({ ...newEdition("booklet"), exam: { answers: "booklet", question_text: false } })).toMatch(/ Prints the answer spaces alone/);
  expect(editionHint(newEdition("paper"))).not.toMatch(/answer/);
});

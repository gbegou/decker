import { expect, test } from "vitest";
import { copyNames, editionHint, editionId, editionName, newEdition, tagsOf, toHandOut } from "./editions.svelte";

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

test("all the editions are those made for someone: everything only when nobody made any", () => {
  const ids = (...all: string[]) => toHandOut(all.map(newEdition)).map((one) => one.id);
  expect(ids("", "questions", "booklet", "all")).toEqual(["", "questions", "booklet", "all"]);
  expect(ids("paper", "key", "booklet", "all")).toEqual(["paper", "key", "booklet"]);
  expect(ids("talk", "handout", "all")).toEqual(["talk", "handout"]);
});

test("the files of several editions have their names, and no two the same", () => {
  const named = (id: string, name: string) => ({ ...newEdition(id), name });
  // In the language of the document: those of a French exam, whatever the interface.
  const words = { paper: "Sujet", questions: "Énoncé", booklet: "Cahier de réponses", all: "Tout" };
  expect(copyNames(["", "questions", "booklet", "all"].map(newEdition), words)).toEqual(["Sujet", "Énoncé", "Cahier de réponses", "Tout"]);
  // A document that is no exam keeps the name typed, and a name has no sign that Windows refuses.
  expect(copyNames([newEdition(""), named("b", "Team: A/B"), newEdition("all")], words)).toEqual(["", "Team- A-B", "Tout"]);
  expect(copyNames([named("key", "Key"), named("key-2", "key")], words)).toEqual(["Key (key)", "key (key-2)"]);
  expect(copyNames([newEdition("talk"), newEdition("handout")], { talk: "Exposé" })).toEqual(["Exposé", "handout"]);
});

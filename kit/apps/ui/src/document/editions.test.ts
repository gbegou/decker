import { expect, test } from "vitest";
import { editionId, editionName, tagsOf } from "./editions.svelte";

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
  expect(editionName({ id: "key", name: "", shows: [], values: "" })).toBe("key");
});

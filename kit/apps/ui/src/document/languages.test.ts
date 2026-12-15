import { expect, test } from "vitest";
import { choices, isTag, languageName, languageOf, NO_PROOFING } from "./languages";

test("tags have names, with their region", () => {
  expect(languageName("en-GB")).toBe("English (United Kingdom)");
  expect(languageName("fr")).toBe("French");
  expect(languageName("en")).toBe("English");
  expect(languageName(NO_PROOFING)).toBe("No proofing");
  expect(languageName("sr-Latn")).toBe("sr-Latn");
  expect(languageOf("pt-BR")).toBe("pt");
});

test("the list starts with the document's own, and each tag shows once", () => {
  const list = choices([
    { tag: "fr", document: false, has_dictionary: true, source: "built-in French" },
    { tag: "de", document: false, has_dictionary: false, source: null },
    { tag: "en-GB", document: true, has_dictionary: true, source: "built-in English (US)" },
  ]);
  expect(list.map((choice) => choice.tag).slice(0, 5)).toEqual([null, NO_PROOFING, "fr", "de", "en-GB"]);
  const tags = list.map((choice) => choice.tag);
  expect(new Set(tags).size).toBe(tags.length);
  expect(list.find((choice) => choice.tag === "de")?.note).toBe("no dictionary");
  // The first of the common languages that are not used starts their part.
  expect(list.filter((choice) => choice.common)).toHaveLength(1);
  expect(tags).toContain("pt-BR");
});

test("a typed tag is checked for its shape", () => {
  expect(isTag("sr-Latn")).toBe(true);
  expect(isTag("en-GB")).toBe(true);
  expect(isTag("english language")).toBe(false);
  expect(isTag("e")).toBe(false);
});

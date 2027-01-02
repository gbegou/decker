import { expect, test } from "vitest";
import { blockOf, languageAt, languageChange, languageSet } from "./languageChoice";

const at = (block: number, offset: number) => ({ block, part: { type: "Body" } as const, offset });
const text = { type: "Text", value: { anchor: at(7, 1), focus: at(7, 4) } } as const;

test("the words selected take a language as a style", () => {
  expect(languageChange("selection", "fr", text)).toEqual({ input: { type: "Style", value: { type: "Language", value: "fr" } } });
  expect(languageChange("selection", null, text)).toEqual({ input: { type: "Style", value: { type: "Language", value: null } } });
  expect(languageChange("selection", "fr", { type: "Block", value: 7 })).toBeNull();
});

test("a paragraph takes it as a command on its block", () => {
  expect(languageChange("paragraph", "zxx", text)).toEqual({
    command: { type: "SetBlockLanguage", value: { block: 7, language: "zxx" } },
  });
  expect(languageChange("paragraph", null, { type: "Block", value: 3 })).toEqual({
    command: { type: "SetBlockLanguage", value: { block: 3, language: null } },
  });
  expect(languageChange("paragraph", "fr", { type: "Nothing" })).toBeNull();
  expect(blockOf(undefined)).toBeNull();
});

test("the nearest language wins", () => {
  expect(languageAt("fr", "de", "en-GB")).toBe("fr");
  expect(languageAt(null, "de", "en-GB")).toBe("de");
  expect(languageAt(null, null, "en-GB")).toBe("en-GB");
  expect(languageAt(undefined, null, "")).toBe("en");
});

test("the list ticks the language set on its target, not one inherited", () => {
  expect(languageSet("selection", "fr", "de")).toBe("fr");
  expect(languageSet("paragraph", "fr", "de")).toBe("de");
  expect(languageSet("selection", null, "de")).toBeNull();
});

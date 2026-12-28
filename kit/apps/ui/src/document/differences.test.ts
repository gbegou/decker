import { expect, test } from "vitest";
import { fieldName, lineName, lineValue, titleOf } from "./differences";

test("a choice is named in the words of the panels", () => {
  expect(titleOf({ of: "title", name: "numbers_on_demand" })).toBe("Title block: Number on demand");
  expect(titleOf({ of: "entry", name: "doe" })).toBe("Bibliography entry doe");
  expect(titleOf({ of: "notation", name: "groups.waves" })).toBe("Notation group waves");
  expect(fieldName("picture", "author")).toBe("Credit");
  expect(fieldName("title", "house_number")).toBe("house number");
});

test("a value is read without the marks of the file, and a name the card has is not said twice", () => {
  const language = { name: "language", value: "en-GB" };
  expect(lineName({ of: "title", name: "language" }, language)).toBe("");
  expect(lineValue({ of: "title" }, language)).toBe("English (United Kingdom)");
  expect(lineValue({ of: "title" }, { name: "hide_authors", value: "true" })).toBe("Yes");
  expect(lineName({ of: "entry", name: "doe" }, { name: "year", value: "2003" })).toBe("Year");
});

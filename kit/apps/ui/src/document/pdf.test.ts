import { expect, test } from "vitest";
import { asked, levelName, listOf, needsTags, readsAsPages, standardOf } from "./pdf";

test("a list of pages is read, or said to be wrong before the export", () => {
  for (const list of ["", " ", "3", "1-3, 7", "9-", "-2", "2–4", "1,"]) expect(readsAsPages(list), list).toBe(true);
  for (const list of ["a", "1.5", "-", ",", "1-2-3", "1 2"]) expect(readsAsPages(list), list).toBe(false);
});

test("a standard is known by its name, and those about tags say so", () => {
  expect(standardOf("A-2B").words).toBe("pdf.archive");
  expect(standardOf("a-3a")).toEqual({ value: "a-3a", words: null, hint: "pdf.otherTagsHint" });
  expect(levelName("a-1b")).toBe("PDF/A-1b");
  expect(["ua-1", "a-2a", "a-2b", "a-4", ""].map(needsTags)).toEqual([true, true, false, false, false]);
});

test("a field typed back to the title block follows it again, and an empty one writes nothing", () => {
  expect(asked("Tides", "Tides")).toBeNull();
  expect(asked("", "Tides")).toBe("");
  expect(asked(listOf("Ana, Ben,"), ["Ana", "Ben"])).toBeNull();
  expect(asked(listOf(""), ["Ana"])).toEqual([]);
});

import { expect, test } from "vitest";
import { documentCounts } from "./pages";

test("the status bar adds the selection and the section when there are some", () => {
  expect(documentCounts(2, 100).map((count) => count.name)).toEqual(["pages", "words"]);
  const counts = documentCounts(2, 100, 3, 40);
  expect(counts.map((count) => count.text)).toEqual(["Page 1 of 2", "100 words", "3 words selected", "40 in this section"]);
  // A document just opened is not said to be empty.
  expect(documentCounts(0, null).map((count) => count.name)).toEqual(["pages"]);
  expect(documentCounts(0, null)[0]?.text).not.toMatch(/0/);
  // A section as long as the document is not worth a second number.
  expect(documentCounts(1, 100, null, 100)).toHaveLength(2);
});

test("the status bar says which page is read, with the number printed on it when it is another", () => {
  const said = (pages: number, rank: number, label: string | null) => documentCounts(pages, 100, null, null, false, { rank, label })[0]?.text;
  expect(said(1, 0, "1")).toBe("1 page");
  expect(said(12, 4, "5")).toBe("Page 5 of 12");
  expect(said(12, 4, null)).toBe("Page 5 of 12");
  expect(said(12, 2, "iii")).toBe("Page iii (3 of 12)");
  // Pages were just taken away: the last one there is.
  expect(said(2, 6, null)).toBe("Page 2 of 2");
});

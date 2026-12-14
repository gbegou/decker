import { expect, test } from "vitest";
import { documentCounts } from "./pages";

test("the status bar adds the selection and the section when there are some", () => {
  expect(documentCounts(2, 100).map((count) => count.name)).toEqual(["pages", "words"]);
  const counts = documentCounts(2, 100, 3, 40);
  expect(counts.map((count) => count.text)).toEqual(["2 pages", "100 words", "3 selected", "40 in this section"]);
  // A section as long as the document is not worth a second number.
  expect(documentCounts(1, 100, null, 100)).toHaveLength(2);
});

import { expect, test } from "vitest";
import { SIZE_NAMES, SLIDE_SIZES, sizeName } from "./sizes";

test("each size offered is found again, and to the point", () => {
  for (const name of SIZE_NAMES) expect(sizeName(SLIDE_SIZES[name])).toBe(name);
  // A4 as a PDF writes it.
  expect(sizeName({ width: 841.89, height: 595.28 })).toBe("a4");
  expect(sizeName({ width: 540, height: 960 })).toBeNull();
});

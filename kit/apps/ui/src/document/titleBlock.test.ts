import { expect, test } from "vitest";
import type { Metadata } from "../wire/Metadata";
import { textOf } from "./plain";
import { titleBlockHas } from "./titleBlock";

/** A title block with a title and a keyword; the rest is of no use here. */
const meta = { title: textOf("The Tanker"), summary: [], keywords: ["long wave"] } as unknown as Metadata;

test("the title block is said to have words, with their capitals or whole when asked", () => {
  const has = (words: string, match_case = false, whole_words = false) => titleBlockHas(meta, { words, match_case, whole_words });
  expect(has("tank")).toBe(true);
  expect(has("tank", true)).toBe(false);
  expect(has("tank", false, true)).toBe(false);
  expect(has("wave", false, true)).toBe(true);
  expect(has("")).toBe(false);
});

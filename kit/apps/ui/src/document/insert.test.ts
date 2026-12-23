import { expect, test } from "vitest";
import { en } from "../words/en";
import type { Text } from "../wire/Text";
import { entryOf, entryText, LISTINGS, wordsOf } from "./insert";
import { textOf } from "./plain";

test("the words of a stretch count characters and skip atoms", () => {
  const text: Text = [
    ...textOf("Spring "),
    { kind: { type: "Math", value: { source: "x" } }, revision: null, comments: [] },
    ...textOf(" tides é"),
  ];
  expect(wordsOf(text, 0, 6)).toBe("Spring");
  // The formula is place 7; the words after it start at 8.
  expect(wordsOf(text, 6, 14)).toBe("tides");
  expect(wordsOf(text, 15, 16)).toBe("é");
});

test("an index entry is written with its levels joined by a bang", () => {
  expect(entryOf(" tide ! spring ")).toEqual(["tide", "spring"]);
  expect(entryOf("")).toEqual([]);
  expect(entryText(["tide", "spring"])).toBe("tide!spring");
});

test("every list of the Insert menu has its words", () => {
  for (const { id } of LISTINGS) {
    expect(en[id]).toBeDefined();
    expect(en[`${id}.help` as keyof typeof en]).toBeDefined();
  }
});

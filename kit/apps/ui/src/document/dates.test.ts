import { expect, test } from "vitest";
import { dayText, signedOn } from "./dates";

test("a day is the one that was written, wherever the reader is", () => {
  const seventh = new Date(2026, 11, 7).toLocaleDateString(undefined, { dateStyle: "medium" });
  expect(dayText("2026-12-07")).toBe(seventh);
  expect(dayText("2026-12-07T23:30:00Z")).toBe(seventh);
});

test("what is not a date is left as it is", () => {
  expect(dayText("last spring")).toBe("last spring");
  expect(signedOn({ author: "Ana", date: "" })).toBe("Ana");
});

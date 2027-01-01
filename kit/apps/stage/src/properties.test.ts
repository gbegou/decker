import { expect, test } from "vitest";
import { keepChoice, SMALL, startsOpen } from "./properties";

test("Properties starts closed in a small window, until the person opens it there", () => {
  const kept = new Map<string, string>();
  const storage = { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) };
  expect(startsOpen(storage, 1300)).toBe(true);
  expect(startsOpen(storage, SMALL - 1)).toBe(false);
  // Closed in a large window, it is there again the next time, and nothing is said of small ones.
  keepChoice(storage, 1300, false);
  expect(startsOpen(storage, 1300)).toBe(true);
  keepChoice(storage, 640, true);
  expect(startsOpen(storage, 640)).toBe(true);
  keepChoice(storage, 640, false);
  expect(startsOpen(storage, 640)).toBe(false);
});

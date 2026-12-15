import { expect, test } from "vitest";
import { keepSpelling, spellingWanted, type Keeper } from "./spelling";

const memory = (): Keeper & { kept: Map<string, string> } => {
  const kept = new Map<string, string>();
  return { kept, getItem: (name) => kept.get(name) ?? null, setItem: (name, value) => void kept.set(name, value) };
};

test("spelling is on until the person turns it off", () => {
  const storage = memory();
  expect(spellingWanted(storage)).toBe(true);
  keepSpelling(false, storage);
  expect(spellingWanted(storage)).toBe(false);
  keepSpelling(true, storage);
  expect(spellingWanted(storage)).toBe(true);
});

test("a storage that refuses leaves the default", () => {
  const refusing: Keeper = {
    getItem: () => {
      throw new Error("no");
    },
    setItem: () => {
      throw new Error("no");
    },
  };
  expect(spellingWanted(refusing)).toBe(true);
  expect(() => keepSpelling(false, refusing)).not.toThrow();
  expect(spellingWanted(null)).toBe(true);
});

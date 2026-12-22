import { expect, test } from "vitest";
import { letterCommand } from "./keys";

test("the letters of a speaker run their commands, in either case", () => {
  expect(letterCommand("w")).toBe("talkWhite");
  expect(letterCommand("W")).toBe("talkWhite");
  expect(letterCommand(",")).toBe("talkWhite");
  expect(letterCommand("F")).toBe("talkFreeze");
  expect(letterCommand("p")).toBe("toolPen");
  expect(letterCommand("Tab")).toBe("talkOverview");
  expect(letterCommand("x")).toBeNull();
  // The keys of moving on are not letters of this table.
  expect(letterCommand("b")).toBeNull();
  expect(letterCommand("ArrowRight")).toBeNull();
});

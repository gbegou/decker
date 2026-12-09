import { expect, test } from "vitest";
import { clockText, elapsed, lengthText, paused, RESET, running, started } from "./timer";

test("a timer counts while it runs, keeps its count when paused, and starts again from it", () => {
  const going = started(RESET, 1000);
  expect(running(going)).toBe(true);
  expect(elapsed(going, 4000)).toBe(3000);
  // Starting what runs changes nothing.
  expect(started(going, 2000)).toBe(going);
  const stopped = paused(going, 5000);
  expect(running(stopped)).toBe(false);
  expect(elapsed(stopped, 90000)).toBe(4000);
  expect(paused(stopped, 9000)).toBe(stopped);
  expect(elapsed(started(stopped, 10000), 11000)).toBe(5000);
  expect(elapsed(RESET, 10000)).toBe(0);
});

test("times read as minutes and seconds, hours past an hour, and the clock as hours and minutes", () => {
  expect(lengthText(0)).toBe("0:00");
  expect(lengthText(245_900)).toBe("4:05");
  expect(lengthText(3_729_000)).toBe("1:02:09");
  expect(clockText(new Date(2026, 11, 9, 9, 5))).toBe("09:05");
});

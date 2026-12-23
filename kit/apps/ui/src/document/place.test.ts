import { expect, it } from "vitest";
import { besideLine } from "./place";

const window = { width: 1000, height: 700 };
const list = { width: 420, height: 260 };

it("goes under the line when there is room", () => {
  expect(besideLine({ left: 100, top: 100, bottom: 120 }, list, window)).toEqual({ left: 100, top: 124, most: 572 });
});

it("goes over the line near the bottom, and to the left near the right side", () => {
  const { left, top } = besideLine({ left: 900, top: 640, bottom: 660 }, list, window);
  expect([left, top]).toEqual([576, 376]);
});

it("is made shorter when neither side has room for all of it", () => {
  const low = { width: 1000, height: 300 };
  expect(besideLine({ left: 0, top: 140, bottom: 160 }, list, low).most).toBe(132);
});

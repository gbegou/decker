import { expect, it } from "vitest";
import { pictureWidth } from "./width";

it("asks a picture wide enough, and less than twice as wide as the view", () => {
  for (let shown = 101; shown < 3000; shown += 7) {
    const asked = pictureWidth(shown, 1);
    expect(asked).toBeGreaterThanOrEqual(shown);
    expect(asked).toBeLessThan(shown * 2);
  }
});

it("counts the pixels of the screen, and has a narrowest picture", () => {
  expect(pictureWidth(180, 1)).toBe(200);
  expect(pictureWidth(180, 2)).toBe(400);
  expect(pictureWidth(0, 1)).toBe(200);
});

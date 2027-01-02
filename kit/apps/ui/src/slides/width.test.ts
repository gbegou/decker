import { expect, it } from "vitest";
import { pictureScale, pictureWidth } from "./width";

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

it("makes the pictures of a page enough for the zoom, and less than twice as large", () => {
  for (const density of [1, 1.25, 2]) {
    for (let zoom = 0.25; zoom <= 4; zoom += 0.05) {
      const shown = (zoom * 96) / 72;
      const asked = pictureScale(shown, density);
      expect(asked).toBeGreaterThanOrEqual(shown * density);
      expect(asked).toBeLessThan(shown * density * 2);
    }
  }
});

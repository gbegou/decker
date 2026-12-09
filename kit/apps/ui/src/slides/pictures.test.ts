import { expect, test } from "vitest";
import { base64Of, isPicture, pictureName, pictureRect } from "./pictures";

const slide = { width: 960, height: 540 };

test("a picture is known by its ending, else by its media type", () => {
  expect(isPicture("tank.PNG", "")).toBe(true);
  expect(isPicture("blob", "image/jpeg")).toBe(true);
  expect(isPicture("notes.txt", "text/plain")).toBe(false);
});

test("a picture without an ending takes one from its media type", () => {
  expect(pictureName("tank.png", "image/png")).toBe("tank.png");
  expect(pictureName("", "image/png")).toBe("pasted.png");
  expect(pictureName("image", "image/jpeg")).toBe("image.jpg");
});

test("a dropped picture is centred where it was dropped, at its proportions, at most half the slide", () => {
  const rect = pictureRect({ width: 2000, height: 1000 }, { x: 300, y: 200 }, slide);
  expect(rect.width).toBe(480);
  expect(rect.height).toBe(240);
  expect([rect.x + rect.width / 2, rect.y + rect.height / 2]).toEqual([300, 200]);
});

test("a picture dropped near a side stays on the slide, and a small one keeps its size", () => {
  const rect = pictureRect({ width: 100, height: 50 }, { x: 950, y: 5 }, slide);
  expect(rect).toEqual({ x: 860, y: 0, width: 100, height: 50 });
});

test("a pasted picture of unknown size goes in the middle at 4:3", () => {
  const rect = pictureRect(null, null, slide);
  expect(rect.width / rect.height).toBeCloseTo(4 / 3);
  expect(rect.x + rect.width / 2).toBe(480);
});

test("bytes are written in base64", () => {
  expect(base64Of(new TextEncoder().encode("PNG!"))).toBe("UE5HIQ==");
  expect(base64Of(new Uint8Array(100000)).length).toBe(133336);
});

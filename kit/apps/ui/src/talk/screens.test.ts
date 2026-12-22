import { expect, test } from "vitest";
import { chooseLayout, remembering, screensKey, swapped, type ScreenInfo } from "./screens";

const laptop: ScreenInfo = { name: "eDP-1", x: 0, y: 0, width: 1920, height: 1200, primary: true };
const projector: ScreenInfo = { name: "HDMI-1", x: 1920, y: 0, width: 1280, height: 720, primary: false };
const large: ScreenInfo = { name: "DP-2", x: -2560, y: 0, width: 2560, height: 1440, primary: false };

test("the presenter keeps the main screen and the audience goes on the largest other", () => {
  expect(chooseLayout([projector, laptop], {})).toEqual({ presenter: 1, audience: 0 });
  expect(chooseLayout([laptop, projector, large], {})).toEqual({ presenter: 0, audience: 2 });
});

test("with one screen there is no audience's window", () => {
  expect(chooseLayout([laptop], {})).toEqual({ presenter: 0, audience: null });
  expect(chooseLayout([], {})).toEqual({ presenter: 0, audience: null });
  expect(swapped({ presenter: 0, audience: null })).toEqual({ presenter: 0, audience: null });
});

test("a swap is remembered for the same screens, in whatever order they come", () => {
  const screens = [laptop, projector];
  const turned = swapped(chooseLayout(screens, {}));
  expect(turned).toEqual({ presenter: 1, audience: 0 });
  const kept = remembering(screens, turned, {});
  expect(chooseLayout([projector, laptop], kept)).toEqual({ presenter: 0, audience: 1 });
  // Another room: the usual layout.
  expect(chooseLayout([laptop, large], kept)).toEqual({ presenter: 0, audience: 1 });
  expect(screensKey([projector, laptop])).toBe(screensKey([laptop, projector]));
});

import { expect, test } from "vitest";
import type { Pressed } from "../commands/shortcut";
import { canvasAction } from "./keys";

const press = (key: string, held: Partial<Pressed> = {}): Pressed => ({
  key,
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ...held,
});

test("an arrow nudges by a point, by ten with shift", () => {
  expect(canvasAction(press("ArrowLeft"))).toEqual({ type: "nudge", by: { x: -1, y: 0 } });
  expect(canvasAction(press("ArrowDown", { shiftKey: true }))).toEqual({ type: "nudge", by: { x: 0, y: 10 } });
});

test("delete, escape, tab and enter have their meaning; shortcuts are left to the app", () => {
  expect(canvasAction(press("Delete"))).toEqual({ type: "delete" });
  expect(canvasAction(press("Backspace"))).toEqual({ type: "delete" });
  expect(canvasAction(press("Escape"))).toEqual({ type: "deselect" });
  expect(canvasAction(press("Tab", { shiftKey: true }))).toEqual({ type: "next", back: true });
  expect(canvasAction(press("Enter"))).toEqual({ type: "edit" });
  expect(canvasAction(press("ArrowLeft", { ctrlKey: true }))).toBeNull();
  expect(canvasAction(press("a", { ctrlKey: true }))).toBeNull();
  expect(canvasAction(press("a"))).toEqual({ type: "type" });
});

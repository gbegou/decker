import { expect, test } from "vitest";
import { nameKeys } from "./keyNames";

/** A key as the web view hands it over. */
function pressed(target: EventTarget, type: string, key: string, code: string): void {
  // The tests have no window, so no keyboard events: an event with the two fields read.
  target.dispatchEvent(Object.defineProperties(new Event(type), { key: { value: key, configurable: true }, code: { value: code } }));
}

test("Tab with Shift is Tab for everything that listens, whatever the web view calls it", () => {
  const target = new EventTarget();
  nameKeys(target);
  const heard: string[] = [];
  for (const type of ["keydown", "keyup"]) target.addEventListener(type, (event) => heard.push((event as KeyboardEvent).key), true);
  pressed(target, "keydown", "Unidentified", "Tab");
  pressed(target, "keyup", "Unidentified", "Tab");
  pressed(target, "keydown", "Unidentified", "Numpad5");
  // What has a name keeps it, and what is not known stays so.
  pressed(target, "keydown", "é", "Digit2");
  pressed(target, "keydown", "Unidentified", "KeyA");
  expect(heard).toEqual(["Tab", "Tab", "Clear", "é", "Unidentified"]);
});

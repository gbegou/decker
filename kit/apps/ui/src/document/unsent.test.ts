import { expect, test } from "vitest";
import { Unsent } from "./unsent";

test("a field that holds something is known until it has sent it or is gone", () => {
  const unsent = new Unsent();
  let typed = "";
  const sent: string[] = [];
  const send = () => {
    if (typed !== "") sent.push(typed);
    typed = "";
  };
  const release = unsent.hold(send, () => typed !== "");
  expect(unsent.any).toBe(false);
  typed = "Say hello.";
  expect(unsent.any).toBe(true);
  unsent.send();
  expect(sent).toEqual(["Say hello."]);
  expect(unsent.any).toBe(false);
  typed = "Again.";
  release();
  expect(unsent.any).toBe(false);
});

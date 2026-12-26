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

test("the session is told once that something is held, and once that it was sent or the field is gone", () => {
  const told: boolean[] = [];
  const unsent = new Unsent((holds) => told.push(holds));
  let typed = "";
  const release = unsent.hold(
    () => (typed = ""),
    () => typed !== "",
  );
  for (const letter of "Say") {
    typed += letter;
    unsent.noted();
  }
  expect(told).toEqual([true]);
  unsent.send();
  unsent.noted();
  unsent.noted();
  expect(told).toEqual([true, false]);
  typed = "Again.";
  unsent.noted();
  release();
  expect(told).toEqual([true, false, true, false]);
});

import { expect, test } from "vitest";
import { inOrder } from "./ordered";

/** A promise that ends after `ms` milliseconds. */
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

test("calls reach the other side in the order they were made, whatever time each takes", async () => {
  const arrived: string[] = [];
  const send = inOrder(async (letter: string) => {
    // The first is the slowest: sent all at once, it would arrive last.
    await wait(letter === "a" ? 20 : 1);
    arrived.push(letter);
    return letter.toUpperCase();
  });
  const answers = await Promise.all(["a", "b", "c"].map(send));
  expect(arrived).toEqual(["a", "b", "c"]);
  expect(answers).toEqual(["A", "B", "C"]);
});

test("a call that fails does not stop the ones after it", async () => {
  const send = inOrder(async (n: number) => {
    if (n === 1) throw new Error("no");
    return n;
  });
  const first = send(1);
  const second = send(2);
  await expect(first).rejects.toThrow("no");
  await expect(second).resolves.toBe(2);
});

import { expect, test, vi } from "vitest";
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

test("a call that takes long is told about, once; a quick one is not", async () => {
  // The clock is the test's own: on a busy computer a call of 1 ms can take 15.
  vi.useFakeTimers();
  const told: string[] = [];
  const send = inOrder(
    async (letter: string) => {
      await wait(letter === "slow" ? 40 : 1);
      return letter;
    },
    { after: 15, tell: (letter) => told.push(letter) },
  );
  const all = Promise.all([send("quick"), send("slow"), send("after")]);
  await vi.runAllTimersAsync();
  await all;
  vi.useRealTimers();
  expect(told).toEqual(["slow"]);
});

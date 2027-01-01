import { expect, test } from "vitest";
import { Closing } from "./closing";

/** A window that notes what it is told. */
function fake() {
  const told: string[] = [];
  let heard: ((event: { preventDefault(): void }) => Promise<void>) | null = null;
  const closing = new Closing({
    onCloseRequested: async (hear) => {
      // Listening takes a moment, as in the app.
      await new Promise((resolve) => setTimeout(resolve));
      heard = hear;
      told.push("listens");
      return () => void told.push("stops");
    },
    invoke: async (command, values) => void told.push(values ? `${command} ${values.unsaved}` : command),
  });
  /** Asks the window to close: whether it may. */
  const ask = async () => {
    let stays = false;
    await heard?.({ preventDefault: () => (stays = true) });
    return !stays;
  };
  return { closing, told, ask };
}

/** Lets all that waits be done. Counted in turns, not in time: a busy computer may be long over each. */
async function later() {
  for (let turn = 0; turn < 10; turn += 1) await new Promise((resolve) => setTimeout(resolve));
}

test("a window says that it holds unsaved work once it can ask, in order", async () => {
  const { closing, told } = fake();
  closing.listen(async () => true)();
  closing.listen(async () => true);
  await later();
  expect(told).toEqual(["listens", "holds_unsaved true", "holds_unsaved false", "stops", "listens", "holds_unsaved true"]);
});

test("a person who stays stops the quitting", async () => {
  const { closing, told, ask } = fake();
  let answer = false;
  closing.listen(async () => answer);
  await later();
  expect(await ask()).toBe(false);
  // The page says first that it hears: a window whose page says nothing is offered to close by the app.
  expect(told.slice(-2)).toEqual(["hears_close", "stay"]);
  answer = true;
  expect(await ask()).toBe(true);
  expect(told.filter((one) => one === "stay")).toHaveLength(1);
});

test("who quits knows that this window is asked, once the app knows of its unsaved work", async () => {
  const { closing, told, ask } = fake();
  closing.listen(async () => false);
  const asked = closing.quit();
  await later();
  expect(told).toEqual(["listens", "holds_unsaved true", "quit"]);
  void ask();
  expect(await asked).toBe(true);
});

import { expect, test } from "vitest";
import { Leaving } from "./leaving.svelte";
import type { OpenFile } from "./openFile.svelte";

/** A file that notes what is done to it. */
function fake({ unsaved = true, saves = true } = {}) {
  const done: string[] = [];
  /** What the keys pressed meanwhile were told: whether a question shows. */
  const told: unknown[] = [];
  const note = (what: string) => async () => void done.push(what);
  const file = {
    name: "tides",
    inside: () => null,
    order: { until: (asked: Promise<unknown>) => void asked.then((answer) => told.push(answer)) },
    isUnsaved: async () => unsaved,
    saveWhole: async () => (done.push("save"), saves),
    dropChanges: note("drop"),
    close: note("close"),
  } as unknown as OpenFile;
  return { file, done, told };
}

/** Leaves the file, closing it on the way, and answers the question once it is asked. */
async function left(leaving: Leaving, file: OpenFile, answer: "save" | "drop" | "stay"): Promise<void> {
  const over = leaving.leave(file, () => leaving.close(file));
  await new Promise((resolve) => setTimeout(resolve));
  expect(leaving.asked?.name).toBe("tides");
  leaving.asked?.answer(answer);
  await over;
  expect(leaving.asked).toBeNull();
}

test("a file that holds nothing unsaved is left without a question", async () => {
  const { file, done, told } = fake({ unsaved: false });
  const leaving = new Leaving();
  await leaving.leave(file, () => leaving.close(file));
  expect(done).toEqual(["close"]);
  expect(told, "what was typed for a question that is not asked goes nowhere").toEqual([false]);
  let went = false;
  await leaving.leave(null, async () => void (went = true));
  expect(went).toBe(true);
});

test("the answer decides what becomes of the changes", async () => {
  for (const [answer, expected] of [["save", ["save", "close"]], ["drop", ["drop", "close"]], ["stay", []]] as const) {
    const { file, done, told } = fake();
    await left(new Leaving(), file, answer);
    expect(done).toEqual(expected);
    // The keys pressed right after Ctrl+W waited for the question.
    expect(told).toEqual([true]);
  }
});

test("a file that cannot be saved stays open", async () => {
  const { file, done } = fake({ saves: false });
  await left(new Leaving(), file, "save");
  expect(done).toEqual(["save"]);
});

test("one question at a time, and none from what the answer set going", async () => {
  const { file } = fake();
  const leaving = new Leaving();
  let inner = 0;
  const over = leaving.leave(file, () => leaving.leave(file, async () => void (inner += 1)));
  await new Promise((resolve) => setTimeout(resolve));
  await leaving.leave(file, async () => void (inner += 10));
  leaving.asked?.answer("drop");
  await over;
  expect(inner).toBe(1);
});

test("changes dropped for something that failed are asked about again", async () => {
  const { file, done } = fake();
  const leaving = new Leaving();
  const over = leaving.leave(file, async () => Promise.reject(new Error("no such file")));
  await new Promise((resolve) => setTimeout(resolve));
  leaving.asked?.answer("drop");
  await expect(over).rejects.toThrow("no such file");
  await left(leaving, file, "save");
  expect(done).toEqual(["save", "close"]);
});

test("what reads the file of a window that stays open waits until it is saved, and drops nothing", async () => {
  for (const [answer, saves, expected] of [["save", true, true], ["save", false, false], ["stay", true, false]] as const) {
    const { file, done } = fake({ saves });
    const leaving = new Leaving();
    const over = leaving.saved(file);
    await new Promise((resolve) => setTimeout(resolve));
    expect(leaving.asked?.stays).toBe(true);
    leaving.asked?.answer(answer);
    expect(await over).toBe(expected);
    expect(done).toEqual(answer === "save" ? ["save"] : []);
  }
  expect(await new Leaving().saved(fake({ unsaved: false }).file)).toBe(true);
});

import { expect, test } from "vitest";
import { receive, type HandedFiles } from "./handed";

/** A Rust side that hands files over when told, and a window that notes what it is asked. */
function scene(waiting: string[]) {
  let told = () => {};
  const done: string[] = [];
  let shown: string | null = null;
  const handed: HandedFiles = {
    listen: async (listener) => {
      told = listener;
      return () => (told = () => {});
    },
    take: async () => waiting.splice(0),
    openAnother: async (path) => {
      if (path.includes("refused")) throw new Error("refused by the test");
      done.push(`another ${path}`);
    },
  };
  const window = {
    shown: () => shown,
    open: async (path: string) => {
      // Opening takes a while: the next file must wait for it.
      await new Promise((later) => setTimeout(later, 5));
      done.push(`here ${path}`);
      if (!path.includes("broken")) shown = path;
    },
    failed: (why: string) => done.push(why),
  };
  return { done, stop: receive(handed, window), hand: (path: string) => (waiting.push(path), told()) };
}

/** Until all that was handed over found its place. */
const settled = () => new Promise((later) => setTimeout(later, 40));

test("the first file takes the free window, the others get one of their own", async () => {
  const { done, hand, stop } = scene(["/a.dkw", "/b.dkw"]);
  await settled();
  hand("/c.dkw");
  await settled();
  hand("/a.dkw");
  await settled();
  expect(done).toEqual(["here /a.dkw", "another /b.dkw", "another /c.dkw"]);
  stop();
  await settled();
  hand("/d.dkw");
  await settled();
  expect(done).toHaveLength(3);
});

test("a file that cannot be opened leaves the window free, and a refusal is told", async () => {
  const { done, hand } = scene(["/broken.dkw", "/a.dkw", "/refused.dkw"]);
  await settled();
  hand("/b.dkw");
  await settled();
  expect(done).toEqual(["here /broken.dkw", "here /a.dkw", "refused by the test", "another /b.dkw"]);
});

test("a browser hands nothing over", () => {
  receive(undefined, { shown: () => null, open: async () => {}, failed: () => {} })();
});

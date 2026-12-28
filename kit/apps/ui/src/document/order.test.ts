import { expect, it } from "vitest";
import { InOrder } from "./order";

/** Waits until everything already due is done. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 5));

it("the first command of a window asks where things stand, and the next ones do not", async () => {
  const did: string[] = [];
  const order = new InOrder(
    async () => void did.push("answer"),
    () => "page",
  );
  // The document has a caret as it opens: a command that needs one must know of it.
  order.run(() => did.push("link"));
  await settled();
  order.run(() => did.push("copy"));
  expect(did).toEqual(["answer", "link", "copy"]);
});

it("a command waits for what was sent before it, and what is typed after waits for the command", async () => {
  const did: string[] = [];
  let answer = () => {};
  const order = new InOrder(
    () => new Promise((resolve) => (answer = () => (did.push("answer"), resolve()))),
    () => "page",
  );
  order.run(() => did.push("open"));
  answer();
  await settled();
  did.length = 0;
  order.run(() => did.push("copy"));
  order.send(() => did.push("shift+end"));
  // What the command itself sends goes with it, before what was typed after it.
  order.run(() => order.send(() => did.push("comment")));
  order.send(() => did.push("a"));
  expect(did).toEqual(["copy", "shift+end"]);
  answer();
  await settled();
  expect(did).toEqual(["copy", "shift+end", "answer", "comment", "a"]);
});

it("letters typed after a command that opens a field go in that field", async () => {
  const did: string[] = [];
  let keyboard = "page";
  const order = new InOrder(
    () => Promise.resolve(),
    () => keyboard,
    (letters) => did.push(`field: ${letters}`),
  );
  order.send(() => did.push("shift+home"));
  order.run(() => (keyboard = "comment"));
  order.send(() => did.push("W"), "W");
  order.send(() => did.push("h"), "h");
  await settled();
  expect(did).toEqual(["shift+home", "field: Wh"]);
});

it("what a field sends as a command takes the keyboard from it is done, unlike a key", async () => {
  const did: string[] = [];
  let keyboard = "formula";
  const order = new InOrder(
    () => Promise.resolve(),
    () => keyboard,
    (letters) => did.push(`field: ${letters}`),
  );
  order.run(() => (keyboard = "palette"));
  order.change(() => did.push("a = 1"));
  order.send(() => did.push("delete"));
  order.send(() => did.push("E"), "E");
  await settled();
  expect(did).toEqual(["a = 1", "field: E"]);
});

it("what is typed waits for the field of something just put in, also when a command put it in", async () => {
  for (const byCommand of [false, true]) {
    const did: string[] = [];
    let keyboard = "page";
    let opened = (): void => {};
    const order = new InOrder(
      () => Promise.resolve(),
      () => keyboard,
      (letters) => did.push(`field: ${letters}`),
    );
    const insert = () => order.until(new Promise<void>((open) => (opened = open)));
    if (byCommand) order.run(insert);
    else insert();
    order.send(() => did.push("text"), "x");
    await settled();
    expect(did).toEqual([]);
    keyboard = "formula";
    opened();
    await settled();
    expect(did).toEqual(["field: x"]);
  }
});

it("a command that looks at nothing waits for no answer, but keeps its turn behind one that waits", async () => {
  const did: string[] = [];
  let answer = () => {};
  const order = new InOrder(
    () => new Promise((resolve) => (answer = resolve)),
    () => "page",
  );
  order.send(() => did.push("a"), "a");
  order.run(() => did.push("find"), true);
  expect(did).toEqual(["a", "find"]);
  order.run(() => did.push("copy"));
  order.run(() => did.push("find again"), true);
  expect(did).toEqual(["a", "find"]);
  answer();
  await settled();
  expect(did).toEqual(["a", "find", "copy", "find again"]);
});

it("letters typed after a command that looks at nothing go in the field it opens, also when it had to wait", async () => {
  const did: string[] = [];
  let keyboard = "page";
  const order = new InOrder(
    async () => {},
    () => keyboard,
    (letters) => did.push(`field: ${letters}`),
  );
  order.run(() => order.send(() => did.push("new slide")));
  order.run(() => (keyboard = "find"), true);
  order.send(() => did.push("text: w"), "w");
  await settled();
  expect(did).toEqual(["new slide", "field: w"]);
});

it("what waits to know where things stand is told, also when a command before it took the keyboard elsewhere", async () => {
  const did: string[] = [];
  let keyboard = "page";
  const order = new InOrder(
    async () => {},
    () => keyboard,
  );
  order.run(() => (keyboard = "comment"));
  order.whenKnown(() => did.push("known"));
  await settled();
  expect(did).toEqual(["known"]);
  order.whenKnown(() => did.push("at once"));
  expect(did).toEqual(["known", "at once"]);
});

it("goes on when the answer fails", async () => {
  const did: string[] = [];
  const order = new InOrder(
    () => Promise.reject(new Error("closed")),
    () => "page",
  );
  order.send(() => did.push("a"));
  order.run(() => did.push("save"));
  await settled();
  expect(did).toEqual(["a", "save"]);
});

it("what a field held back is sent before a command that waits, not after it", async () => {
  const did: string[] = [];
  const order: InOrder = new InOrder(
    async () => {
      order.send(() => did.push("notes"));
      did.push("asked");
    },
    () => "page",
  );
  order.run(() => did.push("save"));
  await settled();
  expect(did).toEqual(["notes", "asked", "save"]);
});

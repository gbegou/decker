import { expect, it } from "vitest";
import type { Keyboard, KeyPress } from "../commands/keyboard";
import { InOrder } from "./order";

/** A keyboard that is where `at` says, in the text when that is "page", and writes down in `did` what it is given. */
function keyboard(at: () => string | null, did: string[] = []) {
  let held: ((key: KeyPress) => void) | null = null;
  let takes = () => true;
  const it: Keyboard = {
    at,
    inText: () => at() === "page",
    awaitsField: () => false,
    type: (letters) => void did.push(`${at()}: ${letters}`),
    press: (press) => void did.push(`${at()}: <${press.key}>`),
    hold(when, hear) {
      [takes, held] = [when, hear];
      return () => (held = null);
    },
  };
  /** The person presses keys: those not held go where the keyboard is. */
  const press = (...keys: string[]) => {
    for (const key of keys) {
      if (held && takes()) held({ key });
      else it.press({ key });
    }
  };
  return { ...it, pressed: press };
}

/** Waits until everything already due is done. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 5));

it("the first command of a window asks where things stand, and the next ones do not", async () => {
  const did: string[] = [];
  const order = new InOrder(
    async () => void did.push("answer"),
    keyboard(() => "page"),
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
    keyboard(() => "page"),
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

it("letters sent after a command that opens a field go in that field", async () => {
  const did: string[] = [];
  let at = "page";
  const order = new InOrder(
    () => Promise.resolve(),
    keyboard(() => at, did),
  );
  order.send(() => did.push("shift+home"));
  order.run(() => (at = "comment"));
  order.send(() => did.push("W"), "W");
  order.send(() => did.push("h"), "h");
  await settled();
  expect(did).toEqual(["shift+home", "comment: Wh"]);
});

it("what a field sends as a command takes the keyboard from it is done, unlike a key", async () => {
  const did: string[] = [];
  let at = "formula";
  const order = new InOrder(
    () => Promise.resolve(),
    keyboard(() => at, did),
  );
  order.run(() => (at = "palette"));
  order.change(() => did.push("a = 1"));
  order.send(() => did.push("delete"));
  order.send(() => did.push("E"), "E");
  await settled();
  expect(did).toEqual(["a = 1", "palette: E"]);
});

it("what is typed waits for the field of something just put in, also when a command put it in", async () => {
  for (const byCommand of [false, true]) {
    const did: string[] = [];
    let at = "page";
    let opened = (): void => {};
    const order = new InOrder(
      () => Promise.resolve(),
      keyboard(() => at, did),
    );
    const insert = () => order.until(new Promise<void>((open) => (opened = open)));
    if (byCommand) order.run(insert);
    else insert();
    order.send(() => did.push("text"), "x");
    await settled();
    expect(did).toEqual([]);
    at = "formula";
    opened();
    await settled();
    expect(did).toEqual(["formula: x"]);
  }
});

it("a command that looks at nothing waits for no answer, but keeps its turn behind one that waits", async () => {
  const did: string[] = [];
  let answer = () => {};
  const order = new InOrder(
    () => new Promise((resolve) => (answer = resolve)),
    keyboard(() => "page"),
  );
  order.send(() => did.push("a"), "a");
  order.run(() => did.push("find"), { atOnce: true });
  expect(did).toEqual(["a", "find"]);
  order.run(() => did.push("copy"));
  order.run(() => did.push("find again"), { atOnce: true });
  expect(did).toEqual(["a", "find"]);
  answer();
  await settled();
  expect(did).toEqual(["a", "find", "copy", "find again"]);
});

it("letters typed after a command that looks at nothing go in the field it opens, also when it had to wait", async () => {
  const did: string[] = [];
  let at = "page";
  const order = new InOrder(
    async () => {},
    keyboard(() => at, did),
  );
  order.run(() => order.send(() => did.push("new slide")));
  order.run(() => (at = "find"), { atOnce: true });
  order.send(() => did.push("text: w"), "w");
  await settled();
  expect(did).toEqual(["new slide", "find: w"]);
});

it("what waits to know where things stand is told, also when a command before it took the keyboard elsewhere", async () => {
  const did: string[] = [];
  let at = "page";
  const order = new InOrder(
    async () => {},
    keyboard(() => at),
  );
  order.run(() => (at = "comment"));
  order.whenKnown(() => did.push("known"));
  await settled();
  expect(did).toEqual(["known"]);
  order.whenKnown(() => did.push("at once"));
  expect(did).toEqual(["known", "at once"]);
});

/** An order whose session answers when `answer` is called, and what was done. */
function late() {
  const did: string[] = [];
  const window = { at: "page" };
  let answer = () => {};
  const keys = keyboard(() => window.at, did);
  const order = new InOrder(() => new Promise((resolve) => (answer = resolve)), keys);
  return { did, window, order, press: keys.pressed, answer: () => (answer(), settled()) };
}

it("every key pressed after a command that opens something goes there, in order", async () => {
  const { did, window, order, press, answer } = late();
  order.run(() => (window.at = "link"), { opens: true });
  press("a", "Tab", "Enter", "Escape", "ArrowDown");
  expect(did).toEqual([]);
  await answer();
  expect(did).toEqual(["link: <a>", "link: <Tab>", "link: <Enter>", "link: <Escape>", "link: <ArrowDown>"]);
  press("b");
  expect(did.at(-1)).toBe("link: <b>");
});

it("the keys pressed for something that takes its time to open wait for it", async () => {
  const { did, window, order, press, answer } = late();
  order.run(() => void setTimeout(() => (window.at = "help"), 40), { opens: true });
  press("f");
  await answer();
  expect(did).toEqual([]);
  await new Promise((resolve) => setTimeout(resolve, 80));
  expect(did).toEqual(["help: <f>"]);
});

it("the keys pressed for what could not open are dropped, and those of a panel go in the text when it has nothing", async () => {
  const { did, order, press, answer } = late();
  order.run(() => false, { opens: true });
  press("a", "Enter");
  await answer();
  expect(did).toEqual([]);
  order.send(() => {});
  order.run(() => {}, { opens: "perhaps" });
  press("b");
  await answer();
  expect(did).toEqual(["page: <b>"]);
});

it("the keys pressed after a command that changes the text go in the text", async () => {
  const { did, order, press, answer } = late();
  order.run(() => did.push("bold"));
  press("a", "Enter");
  await answer();
  expect(did).toEqual(["bold", "page: <a>", "page: <Enter>"]);
});

it("a command that opens something, asked for behind another, has the keys pressed after it", async () => {
  const { did, window, order, press, answer } = late();
  order.run(() => did.push("new slide"));
  order.run(() => (window.at = "palette"), { atOnce: true, opens: true });
  press("d", "Enter");
  await answer();
  expect(did).toEqual(["new slide", "palette: <d>", "palette: <Enter>"]);
});

it("a key that is itself a command has the keys after it wait for what it opens", async () => {
  const did: string[] = [];
  const window = { at: "page" };
  const keys = keyboard(() => window.at, did);
  const order: InOrder = new InOrder(async () => {}, {
    ...keys,
    press: (key) => (key.key === "F1" ? order.run(() => (window.at = "help"), { opens: true }) : void keys.press(key)),
  });
  order.run(() => (window.at = "link"), { opens: true });
  keys.pressed("a", "F1", "b", "c");
  await settled();
  await settled();
  expect(did).toEqual(["link: <a>", "help: <b>", "help: <c>"]);
});

it("what a command sends after an answer of its own does not wait behind what is typed", async () => {
  const { did, window, order, press } = late();
  order.until(
    (async () => {
      await Promise.resolve();
      order.part(() => order.send(() => did.push("put")));
      window.at = "panel";
    })(),
  );
  press("x");
  await settled();
  expect(did).toEqual(["put", "panel: <x>"]);
});

it("the keys pressed before a click in a field go where they were pressed, and those after it stay in the field", async () => {
  const did: string[] = [];
  const window = { at: "page" };
  const keys = keyboard(() => window.at, did);
  let answer = () => {};
  let click = () => {};
  const order = new InOrder(() => new Promise((resolve) => (answer = resolve)), {
    ...keys,
    press: (key, to) => void did.push(`${to ?? window.at}: <${key.key}>`),
    hold: (takes, held, clicked) => ((click = clicked), keys.hold(takes, held, clicked)),
  });
  order.run(() => {}, { opens: "perhaps" });
  keys.pressed("a");
  click();
  window.at = "date";
  keys.pressed("b");
  answer();
  await settled();
  expect(did).toEqual(["date: <b>", "page: <a>"]);
});

it("a command asked for after a click that is still asking where to go comes after it", async () => {
  const { did, window, order, press } = late();
  window.at = "source";
  let known = () => {};
  void order.inTurn(async (send) => {
    await new Promise<void>((resolve) => (known = resolve));
    send(() => order.send(() => did.push("went")));
  });
  order.run(() => (window.at = "find"), { atOnce: true, opens: true });
  press("a", "Enter");
  expect(did).toEqual([]);
  known();
  await settled();
  expect(did).toEqual(["went", "find: <a>", "find: <Enter>"]);
});

it("goes on when the answer fails", async () => {
  const did: string[] = [];
  const order = new InOrder(
    () => Promise.reject(new Error("closed")),
    keyboard(() => "page"),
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
    keyboard(() => "page"),
  );
  order.run(() => did.push("save"));
  await settled();
  expect(did).toEqual(["notes", "asked", "save"]);
});

it("what is typed while it is not known whether a question comes is for the question, or for nothing, or for the text", async () => {
  for (const [opens, expected] of [[true, ["question: <Enter>"]], [false, []], ["perhaps", ["page: <Enter>"]]] as const) {
    const did: string[] = [];
    let at = "page";
    const keys = keyboard(() => at, did);
    const order = new InOrder(() => Promise.resolve(), keys);
    let known = (_: unknown) => {};
    order.run(() => order.until(new Promise((resolve) => (known = resolve))));
    await settled();
    keys.pressed("Enter");
    expect(did).toEqual([]);
    if (opens === true) at = "question";
    known(opens);
    await settled();
    expect(did).toEqual(expected);
    // The keyboard is free again.
    keys.pressed("b");
    expect(did.at(-1)).toBe(`${at}: <b>`);
  }
});

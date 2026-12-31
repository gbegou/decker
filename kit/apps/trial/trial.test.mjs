// The verbs of a trial, used as a tester uses them: from a shell, with files on the disk.
//
//   npm run trial:test        (in kit/apps, after `cargo build -p decker`)

import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { copyFile, mkdtemp, readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { findIn } from "./seen.mjs";
import { keyOf, parse } from "./verbs.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
let folder;

/** Runs the program of the trials; gives what it prints and whether it succeeded. */
const program = (...words) =>
  new Promise((resolve) => execFile(process.execPath, [join(here, "trial.mjs"), ...words], (error, out, wrong) => resolve({ said: out + wrong, done: !error })));
/** Does a verb that must succeed, and gives what it says. */
async function good(...words) {
  const { said, done } = await program("in", folder, ...words);
  assert.ok(done, `${words.join(" ")}: ${said}`);
  return said;
}
/** Does a verb that must be refused, and gives why. */
async function bad(...words) {
  const { said, done } = await program("in", folder, ...words);
  assert.ok(!done, `${words.join(" ")} was not refused: ${said}`);
  return said;
}

before(async () => {
  folder = join(await mkdtemp(join(tmpdir(), "decker-trial-")), "trial");
  const { said, done } = await program("start", folder);
  assert.ok(done, said);
  assert.match(said, /do help/);
});

after(async () => {
  await program("in", folder, "stop");
  await rm(join(folder, ".."), { recursive: true, force: true });
});

test("options are parted from words, and a typed text is left as it is", () => {
  assert.deepEqual(parse(["click", "Save", "--nth", "2", "--double"]), { verb: "click", words: ["Save"], options: { nth: "2", double: true } });
  assert.deepEqual(parse(["type", "a", "--double"]).words, ["a", "--double"]);
  assert.deepEqual(parse(["type", "--in", "write-2", "a"]), { verb: "type", words: ["a"], options: { in: "write-2" } });
  assert.deepEqual(parse(["scroll", "10", "10", "-300"]).words, ["10", "10", "-300"]);
  assert.throws(() => parse(["click", "--sideways"]), /no option --sideways/);
});

test("keys are understood as people write them", () => {
  const all = { "Ctrl+S": "Control+s", "ctrl+shift+n": "Control+Shift+N", BackSpace: "Backspace", Down: "ArrowDown", "Ctrl++": "Control++", "+": "+", a: "a", "Shift+F5": "Shift+F5" };
  for (const [written, key] of Object.entries(all)) assert.equal(keyOf(written), key);
});

test("words are looked for whole, then at the start, then inside; a label is its field", () => {
  const box = (x, y) => ({ x, y, left: x - 40, right: x + 40, top: y - 10, bottom: y + 10 });
  const controls = [
    { kind: "button", name: "Open…", ...box(100, 100) },
    { kind: "button", name: "Open folder…", ...box(100, 130) },
    { kind: "field", name: "Title", value: "beam", ...box(300, 50) },
  ];
  const texts = [{ text: "Title", ...box(200, 50) }, { text: "Open", ...box(100, 100) }];
  const names = (words) => findIn({ controls, texts }, words).map((one) => `${one.kind} ${one.name}`);
  assert.deepEqual(names("open"), ["button Open…"]);
  assert.deepEqual(names("folder"), ["button Open folder…"]);
  assert.deepEqual(names("Title"), ["field Title"]);
  assert.deepEqual(names("beam"), ["field Title"]);
  assert.deepEqual(names("nowhere"), []);
});

test("a document is made, written, and holds a picture that is dropped", async () => {
  assert.match(await bad("see"), /No window is open/);
  assert.match(await bad("open", "write"), /Add --folder/);
  await good("open", "write", "--folder", join(folder, "ana"), "--person", "ana");
  assert.match(await good("read"), /<New document…>/);
  assert.match(await good("click", "New document"), /asks for a file: “decker document/);
  assert.match(await bad("click", "Open…"), /asks for a file/);
  await good("choose", "Report");
  await stat(join(folder, "ana", "Report.dkw"));
  await good("click", "750", "300");
  assert.match(await good("type", "Two words"), /2 words/);
  await copyFile(join(here, "../../../docs/manual/src/images/write-first.png"), join(folder, "ana", "page.png"));
  await good("drop", "page.png", "750", "300");
  assert.match(await good("wait"), /still/);
  await good("click", "Properties");
  assert.match(await good("read"), /page\.png/);
  assert.match(await good("press", "Ctrl+S"), /Saved/);
  assert.match(await bad("press", "Sideways"), /no key/);
});

test("a menu is read and used, a list is picked from, and what is grey is not clicked", async () => {
  // From the picture back to the text.
  await good("click", "750", "300");
  await good("press", "Ctrl+Home");
  assert.match(await good("menus"), /^Menus: File, Edit/);
  assert.match(await bad("menu", "File", "Teleport"), /shows no “Teleport”/);
  await good("press", "Escape");
  assert.match(await good("click", "Paragraph style"), /A list opened[\s\S]*Heading 1/);
  assert.match(await bad("pick", "Heading 99"), /has no/);
  assert.match(await good("pick", "Heading 1"), /Heading 1/);
  // Escape closes the list, and is not heard by the page.
  await good("click", "Paragraph style");
  await good("press", "Escape");
  assert.match(await bad("pick", "Heading 1"), /No list is open/);
  assert.match(await bad("menu", "Edit", "Redo"), /grey/);
  await good("press", "Escape");
  assert.match(await good("under", "253", "46"), /tooltip: Bold/);
});

test("somebody else has their own program, and the window of a library opens", async () => {
  assert.match(await good("open", "write", "--person", "ben", "--folder", join(folder, "ben")), /write-2 of ben/);
  assert.match(await good("click", "Bibliography library"), /new window is in front: library-1/);
  assert.match(await good("windows"), /\* library-1 .*ben/);
  // One window for a library, whether it was there before the document asked or not.
  await good("click", "New library…");
  await good("choose", "--new", "mine.bib");
  await good("click", "Bibliography library", "--in", "write-2");
  assert.match(await good("windows"), /\* library-1 .*ben/);
  assert.doesNotMatch(await good("windows"), /library-2/);
  await good("close");
  assert.match(await good("click", "Your name", "--in", "write-2"), /Clicked/);
});

test("a window with unsaved work asks before it closes", async () => {
  await good("window", "write-1");
  await good("click", "750", "220");
  await good("type", "more");
  assert.match(await good("close"), /answer yes, or answer no/);
  await good("answer", "no");
  assert.match(await good("windows"), /\* write-1/);
  await good("close");
  assert.match(await good("answer", "yes"), /write-1 has closed/);
});

test("every action is in the record, with its pictures", async () => {
  await good("fault", "the </script> of a page");
  const steps = [];
  new Function("step", await readFile(join(folder, "log.js"), "utf8"))((one) => steps.push(one));
  const refused = JSON.stringify(steps).match(/refused by the policy[^"]*/g);
  assert.equal(refused, null, "the policy of the pages refuses nothing that a trial does");
  assert.equal(steps.at(-1).did, "fault “the </script> of a page”");
  assert.equal(steps.at(-1).kind, "fault");
  const typed = steps.find((one) => one.did === "type “Two words”");
  assert.notEqual(typed.before, typed.after);
  for (const name of [typed.before, typed.after]) assert.ok((await stat(join(folder, "pictures", name))).size > 1000);
  assert.ok(steps.some((one) => !one.done && /Teleport/.test(one.did)));
});

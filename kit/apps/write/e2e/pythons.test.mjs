// decker Write from end to end: choosing the Python that runs macros. A first macro asks which one; the list gets
// decker's own Python from a server, with its progress, and the macro then runs on it; the status bar names it and
// opens the list, where another is chosen, one is entered by its path, and decker's own is removed. On a computer
// without Python, a notice says that macros need one, and a macro that is run asks.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu, TEXT } from "./steps.mjs";

/** A real Python, which the made-up one of the server hands its work to. */
const real = execFileSync("python3", ["-c", "import sys; print(sys.executable)"], { encoding: "utf8" }).trim();

let rig;
let server;
let folder;
/** What decker is told of the file on the server. */
let component;
/** Whether the server gives the file. */
let answers = false;

before(async () => {
  folder = await mkdtemp(join(tmpdir(), "decker-python-"));
  const zip = join(folder, "python.zip");
  // A program that is a script, and its version: what a zip file of decker's own Python must have.
  execFileSync("python3", ["-c", `
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as file:
    program = zipfile.ZipInfo("bin/python3")
    program.external_attr = 0o100755 << 16
    file.writestr(program, '#!/bin/sh\\nexec "' + sys.argv[2] + '" "$@"\\n')
    file.writestr("VERSION", "3.14.11+20260101.1")
`, zip, real]);
  const bytes = await readFile(zip);
  server = createServer((_, answer) => (answers ? answer.end(bytes) : answer.writeHead(404).end())).listen(0, "127.0.0.1");
  await new Promise((resolve) => server.once("listening", resolve));
  component = {
    version: "3.14.11+20260101.1",
    url: `http://127.0.0.1:${server.address().port}/python.zip`,
    sha256: createHash("sha256").update(bytes).digest("hex"),
    size: bytes.length,
  };
  rig = await start({ env: { DECKER_PYTHON_COMPONENT: JSON.stringify(component), DECKER_PYTHON: "", DECKER_OWN_PYTHON: "" } });
  await mkdir(join(rig.settingsFolder, "macros"), { recursive: true });
  await writeFile(join(rig.settingsFolder, "macros", "hello.py"), '"""Say hello"""\nprint("hello")\n');
});
after(async () => {
  await rig.stop();
  server.close();
  await rm(folder, { recursive: true, force: true });
});

test("the first macro asks for a Python, gets decker's own and runs on it", async () => {
  const { page } = await rig.open(TEXT);
  const list = page.getByRole("dialog", { name: "Python interpreter" });
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  await page.locator('[data-menu-entry="Say hello"]').click();
  await list.getByText("Which Python should run your macros?").waitFor();
  const get = list.locator("[data-python=get]");
  await get.waitFor();
  assert.match(await get.innerText(), /Get decker's Python \(about 1 MB\)[\s\S]*Recommended/);

  // The server has no such file: the list says so, and stays.
  await page.keyboard.press("Enter");
  await list.getByRole("alert").getByText(/Could not get decker's Python/).waitFor();
  answers = true;
  await get.click();
  await page.locator("[data-outcome=Done]").waitFor();
  assert.match(await page.locator(".macros").innerText(), /hello/);
  assert.equal(await list.count(), 0);
  const bar = page.locator("[data-status=python]");
  // The version is what the program says, here that of the real one.
  await until(async () => /decker's Python 3\./.test(await bar.innerText()), "the status bar to name it");

  // Another one, by its path, for this document alone.
  await bar.click();
  await list.getByLabel("Document only").check();
  await list.locator("[data-python=path]").click();
  const path = list.getByLabel("Path of a Python program or its folder");
  // Typed at once: the field has the keyboard.
  await page.keyboard.type("/no/such/python");
  assert.equal(await path.inputValue(), "/no/such/python");
  await page.keyboard.press("Enter");
  await list.getByRole("alert").getByText(/There is no Python at/).waitFor();
  // A program that is no Python: what is wrong, and no way to the list that is open already.
  await path.fill("/bin/false");
  await page.keyboard.press("Enter");
  await list.getByRole("alert").getByText(/is not a working Python/).waitFor();
  assert.doesNotMatch(await list.getByRole("alert").innerText(), /Python interpreter/);
  await path.fill(real);
  await page.keyboard.press("Enter");
  await list.waitFor({ state: "detached" });
  await until(async () => /^Python 3\./.test(await bar.innerText()), "the status bar to name the other");
  // The list starts on the one in use.
  await bar.click();
  await list.locator("[aria-selected=true] .badge").getByText("In use").waitFor();
  await page.keyboard.press("Escape");
  assert.match(await readFile(join(rig.settingsFolder, "settings.toml"), "utf8"), /\[document_pythons\]/);

  // Back to automatic, then without decker's own.
  await menu(page, "Macros", "macroInterpreter");
  await list.locator("[data-python=automatic]").click();
  await until(async () => /decker's Python/.test(await bar.innerText()), "decker's own again");
  await bar.click();
  await list.locator("[data-python=remove]").click();
  await get.waitFor();
  await page.keyboard.press("Escape");
  await list.waitFor({ state: "detached" });
});

/** Holds what the program answers about the Pythons until `send` is called: a computer where looking for them takes a while. */
function searchHeld() {
  const held = [];
  let isHeld = true;
  const prepare = (page) =>
    page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((message) => {
        if (isHeld && /"type":"MacroPythons"/.test(String(message))) held.push(() => socket.send(message));
        else socket.send(message);
      });
    });
  const send = () => {
    isHeld = false;
    for (const one of held.splice(0)) one();
  };
  return { prepare, send, asked: () => held.length > 0 };
}

test("the lines of the list stay where they are when the Pythons come in", async () => {
  const search = searchHeld();
  const { page } = await rig.open(TEXT, {}, { prepare: search.prepare });
  await menu(page, "Macros", "macroInterpreter");
  const list = page.getByRole("dialog", { name: "Python interpreter" });
  const lines = list.locator("[data-python]");
  /** Each line by what it does, with how high it is on the screen. */
  const places = () => lines.evaluateAll((all) => all.map((one) => [one.dataset.python, Math.round(one.getBoundingClientRect().top)]));
  await until(search.asked, "the search");
  await lines.first().waitFor();
  const before = await places();
  // Nothing was chosen yet: Enter does nothing, now or a moment later.
  assert.equal(await list.locator("[aria-selected=true]").count(), 0);
  search.send();
  await list.locator("[data-python=get]").waitFor();
  const after = new Map(await places());
  for (const [line, top] of before) assert.equal(after.get(line), top, `${line} moved`);
  assert.deepEqual(before.map(([line]) => line), ["path"]);
  await page.keyboard.press("Escape");
  await page.close();
});

test("without a Python, the buttons of the question wait for the one that gets it", async () => {
  const none = await withoutPython();
  const search = searchHeld();
  try {
    const { page } = await none.open(TEXT, {}, { prepare: search.prepare });
    await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
    await page.locator('[data-menu-entry="Say hello"]').click();
    const question = page.getByRole("dialog", { name: "Macros need Python" });
    await question.getByText("Looking").waitFor();
    assert.equal(await question.getByRole("button").count(), 0);
    search.send();
    await question.locator("[data-answer=get]").waitFor();
    assert.equal(await question.getByRole("button").count(), 3);
  } finally {
    await none.stop();
  }
});

/** The programs of a computer without Python, with a macro of the person. */
async function withoutPython() {
  const none = await start({ env: { DECKER_PYTHON_COMPONENT: JSON.stringify(component), DECKER_PYTHON: "", DECKER_OWN_PYTHON: "", DECKER_NO_OTHER_PYTHON: "1" } });
  await mkdir(join(none.settingsFolder, "macros"), { recursive: true });
  await writeFile(join(none.settingsFolder, "macros", "hello.py"), '"""Say hello"""\nprint("hello")\n');
  return none;
}

test("without a Python, a notice offers decker's own, and Not now is remembered", async () => {
  const none = await withoutPython();
  try {
    const { page } = await none.open(TEXT);
    const notice = page.locator("[data-python-notice]");
    const bar = page.locator("[data-status=python]");
    await notice.getByText("Macros need Python").waitFor();
    assert.equal(await bar.innerText(), "No Python");
    // It takes nothing over: no box, and the panel does not bring a second one.
    assert.equal(await page.getByRole("dialog").count(), 0);

    // What fails is said there, and the way to try again stays.
    answers = false;
    await notice.locator("[data-answer=get]").click();
    await notice.getByText(/Could not get decker's Python/).waitFor();

    await notice.locator("[data-answer=later]").click();
    await notice.waitFor({ state: "detached" });
    await page.reload();
    await until(async () => (await bar.count()) === 1 && (await bar.innerText()) === "No Python", "the status bar to say it");
    await menu(page, "Macros", "toggleMacros");
    await page.locator("[data-python-used]").waitFor();
    assert.equal(await notice.count(), 0, "it was put off");
    // The panel still offers decker's own.
    await page.locator("[data-python-get]").getByText(/Get decker's Python/).waitFor();
    assert.doesNotMatch(await page.locator(".macros").innerText(), /python\.org/);
    // The way back in.
    await bar.click();
    await page.getByRole("dialog", { name: "Python interpreter" }).locator("[data-python=get]").waitFor();
  } finally {
    await none.stop();
  }
});

test("the notice gets decker's Python with one click", async () => {
  const none = await withoutPython();
  answers = true;
  try {
    const { page } = await none.open(TEXT);
    await page.locator("[data-python-notice] [data-answer=get]").click();
    const bar = page.locator("[data-status=python]");
    await until(async () => /decker's Python 3\./.test(await bar.innerText()), "the status bar to name it");
    assert.equal(await page.locator("[data-python-notice]").count(), 0);
  } finally {
    await none.stop();
  }
});

test("without a Python, a macro that is run asks: decker's own, another, or cancel", async () => {
  const none = await withoutPython();
  answers = true;
  try {
    const { page } = await none.open(TEXT);
    const question = page.getByRole("dialog", { name: "Macros need Python" });
    const run = async () => {
      await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
      await page.locator('[data-menu-entry="Say hello"]').click();
      await question.waitFor();
    };
    await run();
    await question.getByRole("button", { name: "Cancel" }).click();
    await question.waitFor({ state: "detached" });
    await run();
    await question.locator("[data-answer=choose]").click();
    await page.getByRole("dialog", { name: "Python interpreter" }).locator("[data-python=path]").waitFor();
    await page.keyboard.press("Escape");
    await run();
    await question.locator("[data-answer=get]").click();
    await page.locator("[data-outcome=Done]").waitFor();
    assert.match(await page.locator(".macros").innerText(), /hello/);
  } finally {
    await none.stop();
  }
});

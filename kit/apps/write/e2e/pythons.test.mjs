// decker Write from end to end: choosing the Python that runs macros. A first macro asks which one; the list gets
// decker's own Python from a server, with its progress, and the macro then runs on it; the status bar names it and
// opens the list, where another is chosen, one is entered by its path, and decker's own is removed.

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
  const component = {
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
  await path.fill("/no/such/python");
  await page.keyboard.press("Enter");
  await list.getByRole("alert").getByText(/There is no Python at/).waitFor();
  await path.fill(real);
  await page.keyboard.press("Enter");
  await list.waitFor({ state: "detached" });
  await until(async () => /^Python 3\./.test(await bar.innerText()), "the status bar to name the other");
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

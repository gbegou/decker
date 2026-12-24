// The end-to-end tests of the diagnosis, the same for decker Write, Stage and Talk: each app's
// `diagnosis.test.mjs` says how its window is opened and typed in, and calls `diagnosisTests`.
//
// What they hold decker to: one action of the person gives what is needed to find a problem, and
// nothing of what they write. A secret word is typed in the document and looked for everywhere.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

/** A word that is only in the document. Its letters are typed one by one. */
export const SECRET = "Zanzibarquium";

/** The names of the files of a zip, and the text of one. */
const names = (file) => execFileSync("unzip", ["-Z1", file], { encoding: "utf8" }).trim().split("\n");
const inside = (file, name) => execFileSync("unzip", ["-p", file, name], { encoding: "utf8", maxBuffer: 1 << 28 });

/**
 * Chooses a command of the Help menu, or of the row a window without menus has.
 * `openHelp` makes that row show first, where a key does.
 */
async function choose(page, command, openHelp) {
  const menu = page.locator("[role=menubar] > .menu > [role=menuitem]", { hasText: "Help" });
  if (await menu.count()) {
    await menu.click();
    await page.locator("[role=menu]").getByText(command, { exact: true }).click();
    return;
  }
  const row = page.locator("[data-diagnosis=row]");
  if (openHelp && !(await row.count())) await openHelp(page);
  await row.getByRole("button", { name: command, exact: true }).click();
}

/**
 * Declares the tests. `app` has: `rig()`, the harness once started; `until`; `open()`, which gives
 * the page of an open document; `type(page, text)`, which types a text in it (absent in Talk, where
 * nothing is typed: the secret is in the presentation); `idleKey`, a key that does nothing there;
 * `openHelp(page)`, for a window whose help is a page of keys; `fail(page)`, which makes the next
 * call be refused by the program and gives the name of that call.
 */
export function diagnosisTests(app) {
  const log = (name) => readFile(join(app.rig().settingsFolder, "logs", name), "utf8").catch(() => "");
  const { until } = app;

  test("Copy diagnostics gives the facts of the window and the document, without its text", async () => {
    const page = await app.open();
    await app.type?.(page, SECRET);
    await choose(page, "Copy diagnostics", app.openHelp);
    const box = page.locator("[data-diagnostics]");
    await box.waitFor();
    const text = await box.inputValue();
    assert.match(text, /no text of a document/);
    for (const section of ["Program", "Computer", "Installation", "Open document 1", "Window", "Calls of the windows", "Typesetting", "Last problems"]) {
      assert.ok(text.includes(`== ${section}`), `${section} in ${text}`);
    }
    assert.match(text, /keyboard: the page (has|does NOT have) it/);
    if (app.type) assert.ok(Number(/keys: (\d+) seen/.exec(text)[1]) >= SECRET.length, text);
    assert.ok(!text.includes(SECRET), text);
    assert.equal(await page.evaluate(() => navigator.clipboard.readText()), text, "the text is on the clipboard");
    await page.keyboard.press("Escape");
    await box.waitFor({ state: "detached" });
    await page.close();
  });

  test("the debug mode follows each key to its end, shows its mark, and stays off the text", async () => {
    const page = await app.open();
    await choose(page, "Debug mode", app.openHelp);
    const mark = page.locator("[data-status=debug]");
    await mark.waitFor();
    assert.match(await mark.innerText(), /decker-debug\.log/);
    if (app.openHelp) await page.keyboard.press("Escape");
    // Typed key by key, so that a letter written in the log would show.
    if (app.type) await app.type(page, SECRET);
    else await page.keyboard.press("ArrowRight");
    await page.keyboard.press(app.idleKey);
    const lines = await until(async () => {
      const text = await log("decker-debug.log");
      return text.includes(`${app.idleKey} (${app.idleKey})`) && text;
    }, "the key to be in the log");
    assert.match(lines, new RegExp(`window::keys: ${app.idleKey} \\(${app.idleKey}\\) in .*: nobody handled it`));
    assert.match(lines, /window::calls: #\d+ \w+/, "the calls of the window are there");
    assert.match(lines, /host::diagnosis::watch: call \w+/, "and the program's side of them");
    if (app.type) assert.match(lines, /window::keys: a letter \(Key…\) in .*: typed/);
    assert.ok(!lines.includes(SECRET));
    assert.ok(!/key: Z|KeyZ/.test(lines), "no letter typed is named");

    // The panel shows what the log says, and goes with the same key.
    await page.keyboard.press("F8");
    const panel = page.locator("[data-debug-panel]");
    await until(async () => (await panel.innerText().catch(() => "")).includes(app.idleKey), "the panel to show the key");
    await page.keyboard.press("F8");
    await panel.waitFor({ state: "detached" });

    await choose(page, "Debug mode", app.openHelp);
    await mark.waitFor({ state: "detached" });
    await page.close();
  });

  test("a call the program refuses is said in the window and is in the log", async () => {
    const page = await app.open();
    const call = await app.fail(page);
    const said = page.locator("[data-refused], .refused[role=alert]");
    await said.waitFor();
    assert.notEqual((await said.innerText()).trim(), "");
    const line = new RegExp(`WARN .*(call ${call}\\b.* refused|refused: )`);
    await until(async () => line.test(await log("decker.log")), "the refusal to be in the log");
    await page.close();
  });

  test("a recorded problem is one file: the diagnostics, the logs, the recording", async () => {
    const page = await app.open();
    const file = join(await mkdtemp(join(tmpdir(), "decker-e2e-zip-")), "problem");
    page.on("dialog", (dialog) => void dialog.accept(file));
    await choose(page, "Record problem", app.openHelp);
    await page.locator("[data-status=recording]").waitFor();
    if (app.openHelp) await page.keyboard.press("Escape");
    if (app.type) await app.type(page, SECRET);
    await page.keyboard.press(app.idleKey);
    await page.locator("[data-status=recording] button").click();
    await page.getByRole("dialog").getByRole("button", { name: "Save…" }).click();
    await page.locator("[data-diagnosis=notice]").waitFor();
    const zip = `${file}.zip`;
    const held = names(zip);
    for (const name of ["diagnostics.txt", "decker.log", "recording.log"]) assert.ok(held.includes(name), `${name} in ${held}`);
    assert.match(inside(zip, "recording.log"), new RegExp(`${app.idleKey} .*nobody handled it`));
    for (const name of held) assert.ok(!inside(zip, name).includes(SECRET), name);
    await page.close();
  });

  test("a last run that did not end properly is told once, with its report", async () => {
    const page = await app.open(async (page) => {
      // The state is changed on its way: only a real app, which marks that it runs, has it.
      await page.routeWebSocket(/.*/, (socket) => {
        const server = socket.connectToServer();
        server.onMessage((message) => {
          const said = String(message);
          const unfinished = `"unfinished":{"started":"2026-01-01T00:00:00.000Z","report":"~/logs/crash-1.txt"}`;
          socket.send(said.includes(`"type":"State"`) ? said.replace(`"unfinished":null`, unfinished) : said);
        });
      });
    });
    const notice = page.locator("[data-diagnosis=unfinished]");
    await notice.waitFor();
    assert.match(await notice.innerText(), /crash-1\.txt/);
    await notice.getByRole("button", { name: "Close" }).click();
    await notice.waitFor({ state: "detached" });
    await page.close();
  });
}

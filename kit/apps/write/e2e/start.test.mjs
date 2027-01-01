// The start screen of decker Write, its boxes used with the keyboard alone, and its window on a small screen.

import assert from "node:assert/strict";
import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { lateCalls } from "../../ui/e2e/page.mjs";
import { start } from "./harness.mjs";
import { menu } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** What the next box for a file proposes; it is closed without an answer. */
const proposed = (page) => new Promise((resolve) => page.once("dialog", (box) => (resolve(box.defaultValue()), void box.dismiss())));

/** The words of what has the keyboard. */
const focused = (page) => page.evaluate(() => document.activeElement?.textContent?.trim() ?? "");

test("the templates open under their button, with the keyboard, and propose their name", async () => {
  const page = await rig.nothingOpen();
  const button = page.getByRole("button", { name: "New from template…" });
  await button.focus();
  await page.keyboard.press("Enter");
  const report = page.getByRole("list", { name: "New from template…" }).getByRole("button").first();
  await report.waitFor();
  assert.equal(await focused(page), "Report", "the first template has the keyboard");
  const [above, list, below] = await Promise.all([button.boundingBox(), report.boundingBox(), page.getByRole("button", { name: "Open…", exact: true }).boundingBox()]);
  assert.ok(above.y < list.y && list.y < below.y, "the templates are between their button and the next one");

  let name = proposed(page);
  await page.keyboard.press("Enter");
  assert.equal(await name, "Report.dkw");

  await page.keyboard.press("Escape");
  await report.waitFor({ state: "detached" });
  assert.equal(await focused(page), "New from template…", "Escape gives the keyboard back");

  name = proposed(page);
  await page.getByRole("button", { name: "New exam…" }).click();
  assert.equal(await name, "Exam.dkw");

  await page.getByRole("button", { name: "Join shared document…" }).click();
  assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")), "Folder or web address");
  await page.close();
});

test("the keys of Print open the PDF box, and Enter exports from a list of it", async () => {
  const { page } = await rig.open("Water.\n");
  await page.keyboard.press("Control+p");
  const box = page.getByRole("dialog", { name: "PDF export" });
  await box.locator(".body:not([inert])").waitFor();
  await box.getByLabel("PDF standard").focus();
  const name = proposed(page);
  await page.keyboard.press("Enter");
  assert.match(await name, /\.pdf$/);
  await page.close();
});

test("on a small screen with large text, the menus and the status bar stay in the window", async () => {
  const { page } = await rig.open("# One\n\nWater.\n");
  // 1280 × 720 at 200 %.
  await page.setViewportSize({ width: 640, height: 360 });
  await page.getByRole("menuitem", { name: "Help", exact: true }).click();
  const menu = await page.getByRole("menu", { name: "Help" }).boundingBox();
  assert.ok(menu.x + menu.width <= 640, `the menu ends at ${menu.x + menu.width}`);
  await page.keyboard.press("Escape");
  const last = await page.locator(".status > :last-child").boundingBox();
  assert.ok(last.x + last.width <= 640 && last.y + last.height <= 360, "the zoom is seen");
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= 640), "nothing is wider than the window");
  await page.close();
});

test("an export that takes time says so, until it is done", async () => {
  let held = null;
  const prepare = (page) =>
    page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((message) => (held ? held.push(() => socket.send(message)) : socket.send(message)));
    });
  const { page, folder } = await rig.open("Water.\n", {}, { prepare });
  await page.keyboard.press("Control+p");
  const box = page.getByRole("dialog", { name: "PDF export" });
  await box.locator(".body:not([inert])").waitFor();
  page.once("dialog", (asked) => {
    // What the program answers from now on comes late, as for a long document.
    held = [];
    void asked.accept(join(folder, "water.pdf"));
  });
  await box.getByRole("button", { name: "Export…" }).click();
  await page.getByRole("status").getByText("Exporting water.pdf…").waitFor();
  const late = held;
  held = null;
  late.forEach((send) => send());
  await page.getByRole("status").getByText("Exported to").waitFor();
  assert.equal(await page.locator("[data-busy]").count(), 0);
  await page.close();
});

test("an import that takes time says so, then that the document opens, under the name of its file", async () => {
  const { page } = await rig.open("Water.\n", {}, { prepare: (made) => lateCalls(made, '"type":"(Import|Open)"', 1200) });
  const from = await mkdtemp(join(tmpdir(), "decker-import-"));
  const source = join(from, "tides.tex");
  await writeFile(source, "\\documentclass{article}\n\\begin{document}\nImported words.\n\\end{document}\n");
  const names = [];
  const answers = [source, join(from, "tides.dkw")];
  const answer = (box) => (names.push(box.defaultValue()), void box.accept(answers.shift()));
  page.on("dialog", answer);
  await menu(page, "File", "importFile");
  await page.getByRole("status").getByText("Importing tides.tex…").waitFor();
  await page.getByRole("status").getByText("Opening tides…").waitFor();
  await page.waitForFunction(() => document.title.startsWith("tides — "));
  assert.equal(names[1], "tides.dkw", "the name proposed is that of the file");
  await page.locator("[data-busy]").waitFor({ state: "detached" });
  await page.close();
});

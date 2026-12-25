// decker Write from end to end: a document with chapters in files of their own.

import assert from "node:assert/strict";
import { access, mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = "Before.\n\n# The tank {#sec:tank}\n\nDeep.\n\n# Tides {#sec:tides}\n\nSee @sec:tank.\n";
const HEADER = '+++\nmain = "../document.md"\n+++\n\n';
const outline = (page) => page.locator("[data-pane=outline]");
const chapter = (page, title) => outline(page).getByRole("button", { name: title });
const isThere = (path) => access(path).then(() => true, () => false);

async function choose(page, menu, command) {
  await page.getByRole("menuitem", { name: menu, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

async function save(page) {
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the document to be saved");
}

test("one command keeps all the chapters in files, and puts them back", async () => {
  const { page, file } = await rig.open(TEXT);
  const [tank, tides] = ["tank", "tides"].map((name) => join(file, "..", "chapters", `${name}.md`));
  await choose(page, "Edit", "chaptersInFiles");
  await until(async () => (await outline(page).locator("svg").count()) === 2, "the outline to show the files");
  assert.equal(await isThere(tank), false, "nothing is written before a save");
  await save(page);
  assert.equal(await readFile(tank, "utf8"), `${HEADER}# The tank {#sec:tank}\n\nDeep.\n`);
  assert.equal(await readFile(file, "utf8"), 'Before.\n\n::: {.chapter file="chapters/tank.md"}\n:::\n\n::: {.chapter file="chapters/tides.md"}\n:::\n');

  await choose(page, "Edit", "chaptersInFiles");
  await until(async () => (await outline(page).locator("svg").count()) === 0, "no files");
  await save(page);
  assert.equal(await readFile(file, "utf8"), TEXT);
  assert.deepEqual([await isThere(tank), await isThere(tides)], [false, false]);
  await page.close();
});

test("the menu of a chapter keeps it alone in a file, and its properties give the file another name", async () => {
  const { page, file } = await rig.open(TEXT);
  await chapter(page, "Tides").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Keep in own file" }).click();
  await until(async () => (await outline(page).locator("svg").count()) === 1, "one file");
  await chapter(page, "Tides").click();
  await page.keyboard.press("F4");
  const field = page.locator("[data-field=chapterFile]");
  await until(async () => (await field.inputValue()) === "chapters/tides.md", "the name of the file");
  // A name that cannot be is refused, with the reason, and the field shows the one there is.
  await field.fill("../out.md");
  await field.press("Enter");
  await page.locator("[data-refused]").waitFor();
  assert.equal(await field.inputValue(), "chapters/tides.md");
  await field.fill("chapters/sea.md");
  await field.press("Enter");
  await until(async () => (await field.inputValue()) === "chapters/sea.md", "the new name");
  await page.locator("[data-pane=text]").click();
  await save(page);
  assert.match(await readFile(join(file, "..", "chapters", "sea.md"), "utf8"), /# Tides/);

  await chapter(page, "Tides").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Keep in main file" }).click();
  await until(async () => (await outline(page).locator("svg").count()) === 0, "no file");
  await page.close();
});

test("the Source panel shows the whole, says the file of what the cursor is in, and can be typed in", async () => {
  const { page, file } = await rig.open(TEXT);
  await choose(page, "Edit", "chaptersInFiles");
  await chapter(page, "Tides").click();
  await page.keyboard.press("Control+Alt+s");
  const pane = page.locator("[data-pane=source]");
  const kept = (name) => until(async () => (await pane.locator("[data-source-file]").innerText()) === `File: ${name}`, `the panel to say ${name}`);
  await kept("chapters/tides.md");
  await chapter(page, "The tank").click();
  await kept("chapters/tank.md");
  await pane.getByRole("button", { name: "Typst", exact: true }).click();
  await kept("chapters/tank.md");
  await pane.getByRole("button", { name: "decker", exact: true }).click();
  await pane.locator(".cm-line", { hasText: "Before." }).click();
  await kept("document.md");
  await pane.locator(".cm-line", { hasText: "Deep." }).click();
  await page.keyboard.press("End");
  await page.keyboard.type(" Cold.");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Not saved", "the text to be sent");
  await save(page);
  assert.match(await readFile(join(file, "..", "chapters", "tank.md"), "utf8"), /Deep\.\sCold\./);

  // The labels are in the margin whatever the file.
  await choose(page, "View", "showLabels");
  await until(async () => (await page.locator("[data-label-mark]").count()) === 2, "the labels");
  await page.close();
});

test("a chapter whose file is missing is a problem, a click goes to it, and its place is kept", async () => {
  const folder = await mkdtemp(join(tmpdir(), "decker-e2e-thesis-"));
  await mkdir(join(folder, "chapters"));
  const line = (name) => `::: {.chapter file="chapters/${name}.md"}\n:::\n`;
  const main = `${line("tank")}\n${line("tides")}`;
  await writeFile(join(folder, "document.md"), main);
  await writeFile(join(folder, "chapters", "tides.md"), `${HEADER}# Tides\n\nLong.\n`);
  const page = await rig.openAt(folder);
  await outline(page).getByText("Chapter not read: chapters/tank.md").waitFor();
  const problem = page.locator(".problems button", { hasText: "chapters/tank.md is not found" });
  await problem.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" Wide.");
  await save(page);
  assert.equal(await readFile(join(folder, "document.md"), "utf8"), main);
  // Its file comes back: it is read.
  await writeFile(join(folder, "chapters", "tank.md"), `${HEADER}# The tank\n\nDeep.\n`);
  await chapter(page, "The tank").waitFor();
  await until(async () => (await page.locator(".problems button").count()) === 0, "no problem left");
  await page.close();
});

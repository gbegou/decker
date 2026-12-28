// decker Write from end to end: a chapter open alone in a window of its own, beside the whole
// document or without it.

import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu, save } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const HEADER = '+++\nmain = "../document.md"\n+++\n\n';
const TANK = `${HEADER}# The tank {#sec:tank}\n\nDeep.\n\n$$ c = d $$\n`;
const THEORY = `${HEADER}# Theory {#sec:theory}\n\nLong.\n\n$$ a = b $$\n`;
const place = (name) => `::: {.chapter file="chapters/${name}.md"}\n:::\n`;
const MAIN = `+++\ntitle = "Tides"\n[layout.headings]\nchapters = true\n+++\n\n${place("theory")}\n${place("tank")}`;

/** Writes the document in a new folder. */
async function thesis() {
  const folder = await mkdtemp(join(tmpdir(), "decker-e2e-alone-"));
  await mkdir(join(folder, "chapters"));
  await writeFile(join(folder, "document.md"), MAIN);
  await writeFile(join(folder, "chapters", "tank.md"), TANK);
  await writeFile(join(folder, "chapters", "theory.md"), THEORY);
  return folder;
}

const outline = (page) => page.locator("[data-pane=outline]");
const row = (page, title) => outline(page).getByRole("button", { name: title });
const bar = (page) => page.locator("[data-chapter-alone]");

/** Opens a chapter from the outline of the whole document, and gives its window. */
async function alone(page, title) {
  await row(page, title).click({ button: "right" });
  const line = page.getByRole("menuitem", { name: "Open chapter alone" });
  const [popup] = await Promise.all([page.waitForEvent("popup"), line.click()]);
  popup.on("pageerror", (error) => {
    throw error;
  });
  await popup.waitForSelector(".sheet img");
  return popup;
}

/** Exports a PDF with what the box says, and gives how many pages it has. */
async function pagesOf(page, folder, part) {
  const target = join(folder, `${part}.pdf`);
  await page.keyboard.press("Control+Shift+E");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  await box.locator("[data-field=part]").selectOption(part);
  page.once("dialog", (dialog) => dialog.accept(target));
  await box.getByRole("button", { name: "Export…" }).click();
  const pdf = await until(() => readFile(target, "latin1").catch(() => null), "the PDF file");
  await page.locator(".question", { hasText: target }).getByRole("button", { name: "Close" }).click();
  return Number(/<xmpTPg:NPages>(\d+)</.exec(pdf)?.[1]);
}

test("a chapter opens alone from the outline, is written beside the whole, and gives its PDF or that of the whole", async () => {
  const folder = await thesis();
  const page = await rig.openAt(folder);
  const chapter = await alone(page, "The tank");
  assert.match(await bar(chapter).innerText(), /chapters\/tank\.md/);
  assert.equal(await chapter.title(), `tank.md — ${basename(folder)} — decker Write`);
  assert.equal(await row(chapter, "Theory").count(), 0, "only its own sections");

  // What is common to the chapters is not offered here.
  await chapter.getByRole("menuitem", { name: "Edit", exact: true }).click();
  assert.equal(await chapter.locator("[data-menu-command=chaptersInFiles]").count(), 0);
  await chapter.keyboard.press("Escape");
  await row(chapter, "The tank").click({ button: "right" });
  assert.equal(await chapter.getByRole("menuitem", { name: "Keep in main file" }).count(), 0);

  await row(chapter, "The tank").click();
  await chapter.keyboard.press("ArrowDown");
  await chapter.keyboard.press("End");
  await chapter.keyboard.type(" Cold.");
  assert.equal(await pagesOf(chapter, folder, "chapter"), 1);
  assert.equal(await pagesOf(chapter, folder, "whole"), 3, "the title and two chapters");
  await save(chapter);
  assert.match(await readFile(join(folder, "chapters", "tank.md"), "utf8"), /Deep\.\sCold\./);
  assert.equal(await readFile(join(folder, "document.md"), "utf8"), MAIN);
  // The window of the whole takes it in by itself.
  await menu(page, "View", "toggleSource");
  await page.locator("[data-pane=source] .cm-line", { hasText: "Cold." }).waitFor();

  // It was the person who saved it: nothing to tell. What someone else does to another one is told.
  assert.equal(await page.locator(".question").count(), 0);
  await writeFile(join(folder, "chapters", "theory.md"), THEORY.replace("Long.", "Longer."));
  await page.getByText("Reloaded: chapters/theory.md changed on disk").waitFor();
  await page.getByRole("button", { name: "Close", exact: true }).click();

  // Work here that is not saved would not be in the window of the chapter.
  await row(page, "Theory").click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.type("Very ");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Not saved", "the text to be sent");
  await row(page, "Theory").click({ button: "right" });
  const question = page.getByRole("alertdialog");
  await page.getByRole("menuitem", { name: "Open chapter alone" }).click();
  await question.waitFor();
  assert.deepEqual(await question.getByRole("button").allInnerTexts(), ["Cancel", "Save"], "nothing is dropped: the document stays open");
  await page.keyboard.press("Escape");
  await until(async () => (await question.count()) === 0, "the question to go");
  assert.equal(await page.locator("[data-status=saved]").innerText(), "Not saved");
  await row(page, "Theory").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Open chapter alone" }).click();
  const [theory] = await Promise.all([page.waitForEvent("popup"), question.getByRole("button", { name: "Save" }).click()]);
  await theory.waitForSelector(".sheet img");
  assert.match(await readFile(join(folder, "chapters", "theory.md"), "utf8"), /Very /);
  await theory.close();
  await chapter.close();
  await page.close();
});

test("a chapter of a file is saved in the file, and is opened alone without the whole", async () => {
  const folder = await thesis();
  const page = await rig.openAt(folder);
  const file = join(folder, "Thèse 1&2.dkw");
  page.once("dialog", (dialog) => dialog.accept(file));
  await page.keyboard.press("Control+Shift+S");
  await until(async () => (await page.title()) === "Thèse 1&2 — decker Write", "the copy");
  const chapter = await alone(page, "The tank");
  await row(chapter, "The tank").click();
  await chapter.keyboard.press("ArrowDown");
  await chapter.keyboard.press("End");
  await chapter.keyboard.type(" Cold.");
  await save(chapter);
  await chapter.close();
  await page.close();
  assert.equal(await readFile(join(folder, "chapters", "tank.md"), "utf8"), TANK, "the folder is another document now");

  const again = await until(() => rig.openAt(join(file, "chapters", "tank.md")).catch(() => null), "the file to be free");
  await menu(again, "View", "toggleSource");
  await again.locator("[data-pane=source] .cm-line", { hasText: "Cold." }).waitFor();
  // No window has the whole: it is opened in this one.
  await bar(again).getByRole("button", { name: "Open main document" }).click();
  await row(again, "Theory").waitFor();
  assert.equal(await bar(again).count(), 0);
  assert.equal(await again.title(), "Thèse 1&2 — decker Write");
  await again.close();
});

test("the panel of the document of a chapter says where the title block is", async () => {
  const folder = await thesis();
  const page = await rig.openAt(join(folder, "chapters", "tank.md"));
  await menu(page, "View", "toggleDocument");
  await page.getByText("The title block and the layout belong to the main document.").waitFor();
  await page.close();
});

test("Close asks about the changes of a chapter, then its window goes and the whole one stays", async () => {
  const folder = await thesis();
  const page = await rig.openAt(folder);
  const chapter = await alone(page, "The tank");
  await row(chapter, "The tank").click();
  await chapter.keyboard.type("Not ");
  await chapter.keyboard.press("Control+w");
  const gone = chapter.waitForEvent("close");
  // The window may go before the click is over.
  await chapter.getByRole("alertdialog").getByRole("button", { name: "Don't save" }).click().catch(() => {});
  await gone;
  assert.equal(await readFile(join(folder, "chapters", "tank.md"), "utf8"), TANK);
  // Opened again, the chapter is as its file, and nothing is offered.
  const again = await alone(page, "The tank");
  assert.equal(await row(again, "Not").count(), 0);
  assert.equal(await again.locator("[data-answer=take]").count(), 0);
  await again.close();
  await page.close();
});

test("an export from a chapter's window asks for the chapter or the whole, and proposes the name of what is written", async () => {
  const folder = await thesis();
  const page = await rig.openAt(folder);
  const chapter = await alone(page, "The tank");
  /** Exports to Word with this answer, and gives the name that was proposed. */
  const word = async (part, name) => {
    await menu(chapter, "File", "exportWord");
    let proposed;
    chapter.once("dialog", (dialog) => {
      proposed = basename(dialog.defaultValue());
      void dialog.accept(join(folder, name));
    });
    await chapter.getByRole("alertdialog").locator(`[data-answer=${part}]`).click();
    await until(() => readFile(join(folder, name)).catch(() => null), "the Word file");
    return proposed;
  };
  assert.equal(await word("chapter", "one.docx"), "tank.docx");
  assert.equal(await word("whole", "all.docx"), `${basename(folder)}.docx`);

  // Escape writes nothing.
  await menu(chapter, "File", "exportWord");
  await chapter.getByRole("alertdialog").waitFor();
  await chapter.keyboard.press("Escape");
  await until(async () => (await chapter.getByRole("alertdialog").count()) === 0, "the question to go");

  // The PDF takes the name of what the box says.
  await chapter.keyboard.press("Control+Shift+E");
  const box = chapter.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  await box.locator("[data-field=part]").selectOption("chapter");
  let proposed;
  chapter.once("dialog", (dialog) => {
    proposed = basename(dialog.defaultValue());
    void dialog.dismiss();
  });
  await box.getByRole("button", { name: "Export…" }).click();
  await until(() => proposed, "the question for a name");
  assert.equal(proposed, "tank.pdf");
  await chapter.close();
  await page.close();
});

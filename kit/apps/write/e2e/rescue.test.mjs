// decker Write from end to end, when things go wrong: the program dies before a save, or
// someone else (a co-author's sync folder, another program) writes the file meanwhile.
//
// What a person can lose here is their text: each test ends by reading the file on the disk.

import assert from "node:assert/strict";
import { copyFile, mkdir, mkdtemp, readdir, readFile, rename, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { latePages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = "The tide moves water.\n";
const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/** Looks at the window at each frame from now on; gives a function that says what was missing in it. */
async function watched(page) {
  await page.evaluate(() => {
    const seen = new Set();
    const look = () => {
      const words = document.querySelector("[data-status=words]")?.textContent.trim();
      if (words !== "6 words") seen.add(`words: ${words}`);
      // The page is on the desk; the browser may take a frame or two to draw its picture.
      if (!document.querySelector(".sheet[data-page]")) seen.add("no page");
      window.missing = [...seen];
      requestAnimationFrame(look);
    };
    look();
  });
  return () => page.evaluate(() => window.missing);
}

/** Types at the end of the document and waits until the session has it. */
async function type(page, words) {
  await page.keyboard.press("Control+End");
  const before = await status(page, "words");
  await page.keyboard.type(words);
  await until(async () => (await status(page, "words")) !== before, "the words to be counted");
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
}

/** Saves and gives the file. */
async function saved(page, file) {
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved");
  return readFile(file, "utf8");
}

test("work typed without a pause is kept aside: when the program dies, it is offered at the next opening", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await type(page, " Sand too.");
  // A copy is written aside every 15 seconds, and later on a busy machine; the person never stops typing meanwhile.
  const end = Date.now() + 35_000;
  while (Date.now() < end) {
    await page.keyboard.type("a");
    await page.keyboard.press("Backspace");
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  await rig.crash();
  await page.close();
  assert.equal(await readFile(file, "utf8"), TEXT, "nothing was saved");
  assert.deepEqual((await readdir(folder)).filter((name) => name.includes("recovery")), [], "the work is not in the folder, where others would find it");

  const again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "words")) === "6 words", "the words typed before the crash");
  assert.match(await saved(again, file), /^The tide moves water\.\sSand too\.a?\n$/);
  await again.close();
});

test("work taken back and lost again before a save is offered again; dropped, it is not", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  // Beside the text, where a copy is when the data folder of this computer cannot be written.
  await writeFile(join(folder, ".document.md.recovery"), "Work of the last time.\n");
  await page.close();
  // Taken back, and the program dies at once.
  await rig.crash();
  let again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "words")) === "5 words", "the work of the last time");
  await rig.crash();
  await again.close();
  again = await rig.openAt(folder);
  await again.locator("[data-answer=drop]").click();
  await again.locator("[data-answer=drop]").waitFor({ state: "detached" });
  assert.equal(await status(again, "words"), "4 words");
  await rig.crash();
  await again.close();
  again = await rig.openAt(folder);
  assert.equal(await again.locator("[data-answer=take]").count(), 0, "it is not offered any more");
  // Taken back, then left by "Don't save": not offered either.
  await again.close();
  await writeFile(join(folder, ".document.md.recovery"), "Work of the last time.\n");
  again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "words")) === "5 words", "the work of the last time, again");
  await menu(again, "File", "closeFile");
  await again.getByRole("button", { name: "Don't save" }).click();
  await again.getByRole("button", { name: /New document/ }).waitFor();
  await again.close();
  again = await rig.openAt(folder);
  assert.equal(await again.locator("[data-answer=take]").count(), 0, "what was dropped is not offered");
  await again.close();
  assert.equal(await readFile(file, "utf8"), TEXT);
});

test("work taken back over a file someone else changed since is asked about before it is saved", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await type(page, " Sand too.");
  await page.close();
  const kept = async () => (await readdir(join(rig.settingsFolder, "kept"), { recursive: true }).catch(() => [])).some((name) => name.endsWith(".recovery"));
  await until(kept, "the copy of the work");
  await rig.crash();
  const theirs = `${TEXT}\nBy a co-author.\n`;
  await writeFile(file, theirs);
  const again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await again.locator("[data-question=file-changed]").waitFor();
  await again.keyboard.press("Control+s");
  await again.waitForTimeout(600);
  assert.equal(await readFile(file, "utf8"), theirs, "nothing is written before the answer");
  await again.locator("[data-answer=replace]").click();
  await until(async () => (await readFile(file, "utf8")).includes("Sand too."), "the work in the file");
  await again.close();
});

test("the work of a drawing that was open is told of, and taken back in the drawing", async () => {
  const { page, folder } = await rig.open(TEXT);
  await menu(page, "Insert", "insertDrawing");
  const drawing = page.locator("[data-testid=drawing]");
  await drawing.locator("[data-command=insertRectangle]").click();
  await drawing.locator("rect.frame[data-element]").waitFor();
  const copies = async () => (await readdir(join(rig.settingsFolder, "kept"), { recursive: true }).catch(() => [])).filter((name) => name.endsWith(".recovery"));
  await until(async () => (await copies()).some((name) => name.endsWith("presentation.toml.recovery")) && (await copies()).some((name) => name.endsWith("document.md.recovery")), "the copies of both", 40000);
  await rig.crash();
  await page.close();

  const again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await menu(again, "View", "toggleProblems");
  const problem = again.locator("[data-pane=problems]").getByText("figures/drawing-1.drawing has unsaved work");
  await problem.click();
  await menu(again, "Insert", "editDrawing");
  await again.locator("[data-testid=drawing]").getByRole("button", { name: "Recover" }).click();
  await again.locator("[data-testid=drawing] rect.frame[data-element]").waitFor();
  await again.locator("[data-testid=drawing] [data-command=closeDrawing]").click();
  await problem.waitFor({ state: "detached" });
  await again.close();
});

test("a file changed outside is read again when nothing was typed here", async () => {
  const { page, file } = await rig.open(TEXT);
  await writeFile(file, "The tide moves water, says Ben.\n");
  await page.getByText("Reloaded: the document changed on disk").waitFor();
  await until(async () => (await status(page, "words")) === "6 words", "the words of the co-author");
  await page.close();
});

test("a file changed outside while something is typed here: mine is kept, or theirs is read, as the person says", async () => {
  for (const [answer, expected] of [["replace", /^The tide moves water\.\sSand too\.\n$/], ["reload", /^The tide moves water, says Ben\.\n$/]]) {
    const { page, file } = await rig.open(TEXT);
    await type(page, " Sand too.");
    await writeFile(file, "The tide moves water, says Ben.\n");
    const question = page.locator("[data-question=file-changed]");
    await question.waitFor();
    // Going on working is no answer about the file: a save asks again, and writes nothing.
    await page.locator("[data-answer=keep]").click();
    await question.waitFor({ state: "detached" });
    await page.keyboard.press("Control+s");
    await question.waitFor();
    assert.equal(await readFile(file, "utf8"), "The tide moves water, says Ben.\n");
    await page.locator(`[data-answer=${answer}]`).click();
    await question.waitFor({ state: "detached" });
    await until(async () => (await status(page, "saved")) === "Saved", "the window to say it is in the file");
    if (answer === "replace") {
      assert.match(await readFile(file, "utf8"), expected);
    } else {
      await until(async () => (await status(page, "words")) === "6 words", "the words of the co-author");
      assert.match(await readFile(file, "utf8"), expected);
    }
    await page.close();
  }
});

test("a chapter in a file of its own, changed on both sides, is asked about by its name and read alone", async () => {
  const folder = await mkdtemp(join(tmpdir(), "decker-e2e-rescue-"));
  await mkdir(join(folder, "chapters"));
  const line = (name) => `::: {.chapter file="chapters/${name}.md"}\n:::\n`;
  await writeFile(join(folder, "document.md"), `${line("tank")}\n${line("tides")}`);
  const chapter = (title, text) => `+++\nmain = "../document.md"\n+++\n\n# ${title}\n\n${text}\n`;
  const [tank, tides] = ["tank", "tides"].map((name) => join(folder, "chapters", `${name}.md`));
  await writeFile(tank, chapter("Tank", "Deep."));
  await writeFile(tides, chapter("Tides", "Long."));
  const page = await rig.openAt(folder);
  await type(page, " More.");
  await writeFile(tides, chapter("Tides", "Long, says Ben."));
  const question = page.locator("[data-question=file-changed]");
  await question.waitFor();
  assert.match(await question.innerText(), /chapters\/tides\.md/);
  await page.locator("[data-answer=reload]").click();
  await question.waitFor({ state: "detached" });
  await until(async () => (await status(page, "saved")) === "Saved", "the chapter to be read again");
  assert.equal(await readFile(tides, "utf8"), chapter("Tides", "Long, says Ben."));
  assert.equal(await readFile(tank, "utf8"), chapter("Tank", "Deep."));
  await page.close();
});

/** Makes a document file with the text, by the program itself, and gives its path. */
async function paper(name) {
  const path = join(await mkdtemp(join(tmpdir(), "decker-e2e-rescue-")), name);
  const { page } = await rig.open(TEXT);
  await saveAs(page, path);
  await page.close();
  return path;
}

/** Saves the document of a page as another file, which the page then shows. */
async function saveAs(page, path) {
  page.once("dialog", (dialog) => void dialog.accept(path));
  await page.keyboard.press("Control+Shift+s");
  await until(async () => (await readFile(path).catch(() => null)) !== null, `${path} to be written`);
}

test("a .dkw file renamed after the program died has its unsaved work offered", async () => {
  const file = await paper("paper.dkw");
  const page = await rig.openAt(file);
  await type(page, " Sand too.");
  // The window goes, and the program keeps the work aside; then it dies.
  await page.close();
  const kept = async () => (await readdir(join(rig.settingsFolder, "open"), { recursive: true })).some((name) => name.endsWith(".recovery"));
  await until(kept, "the copy of the work");
  await rig.crash();
  const renamed = file.replace("paper", "submitted");
  await rename(file, renamed);
  const again = await rig.openAt(renamed);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "words")) === "6 words", "the words typed before the crash");
  await again.close();
});

test("Save as takes the unsaved work into the new file, and the old one stays as it was saved", async () => {
  const file = await paper("paper.dkw");
  const before = await readFile(file);
  const page = await rig.openAt(file, latePages);
  await type(page, " Sand too.");
  await until(async () => (await status(page, "words")) === "6 words", "both words to be counted");
  const empty = await watched(page);
  await saveAs(page, file.replace("paper", "copy"));
  await until(async () => (await status(page, "saved")) === "Saved", "the copy to be open");
  assert.equal(await status(page, "words"), "6 words", "the window goes on with the work");
  await page.waitForTimeout(900);
  assert.deepEqual(await empty(), [], "the window never shows less than the work");
  assert.deepEqual(await readFile(file), before);
  // Nothing moved: the cursor is where it was, and what was typed before can be undone.
  await page.keyboard.type(" And rock.");
  await until(async () => (await status(page, "words")) === "8 words", "the words typed in the copy");
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await until(async () => (await status(page, "words")) === "4 words", "the words typed before the copy to be undone");
  await page.close();
  const original = await rig.openAt(file);
  assert.equal(await status(original, "words"), "4 words");
  assert.equal(await original.locator("[data-answer=take]").count(), 0, "the work is in the copy: it is not offered");
  await original.close();
});

test("a file renamed while it is open is made again by a save, and the person is told", async () => {
  const file = await paper("paper.dkw");
  const page = await rig.openAt(file);
  await type(page, " Sand too.");
  await rename(file, file.replace("paper", "submitted"));
  await page.keyboard.press("Control+s");
  await page.locator(".question", { hasText: file }).waitFor();
  assert.ok((await readFile(file)).length > 0);
  await page.close();
});

test("undoing a change of style selects the words again", async () => {
  const { page, file } = await rig.open(TEXT);
  await page.locator("[data-pane=text]").click();
  await page.keyboard.press("Control+Home");
  await page.keyboard.press("Control+Shift+ArrowRight");
  await page.keyboard.press("Control+b");
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Control+z");
  // What is typed now takes the place of the words that are selected.
  await page.keyboard.type("A");
  assert.equal(await saved(page, file), "A tide moves water.\n");
  await page.close();
});

test("a .dkw file another program replaced is not written over before the person says so", async () => {
  // Two document files made by the program itself; the second is then put in the place of the first.
  const [mine, theirs] = [await paper("paper.dkw"), await paper("theirs.dkw")];
  const page = await rig.openAt(mine);
  await type(page, " Sand too.");
  const other = await readFile(theirs);
  await writeFile(mine, other);
  await page.keyboard.press("Control+s");
  await page.locator("[data-question=file-changed]").waitFor();
  assert.deepEqual(await readFile(mine), other, "the file of the co-author is still there");
  assert.equal(await status(page, "saved"), "Not saved", "the window does not say the work is in the file");
  assert.equal(await page.locator("[data-refused]").count(), 0, "it is said once: by the question");
  await page.locator("[data-answer=replace]").click();
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved over");
  assert.notDeepEqual(await readFile(mine), other);
  await page.close();
  const again = await rig.openAt(mine);
  assert.equal(await status(again, "words"), "6 words", "the file holds the work");
  await again.close();
});

test("a copy of a file does not open with what was typed in the file, even when that one was replaced since", async () => {
  const [file, theirs] = [await paper("tides.dkw"), await paper("theirs.dkw")];
  const copy = file.replace("tides.dkw", "copy.dkw");
  await copyFile(file, copy);
  const page = await rig.openAt(file);
  await type(page, " Sand too.");
  await page.close();
  const kept = async () => (await readdir(join(rig.settingsFolder, "open"), { recursive: true })).some((name) => /tides.*\.recovery$/.test(name));
  await until(kept, "the copy of the work");
  await rig.crash();
  await rename(theirs, file);
  const other = await rig.openAt(copy);
  assert.equal(await status(other, "words"), "4 words", "the copy holds what it held");
  assert.equal(await other.locator("[data-answer=take]").count(), 0);
  await other.close();
  const again = await rig.openAt(file);
  await again.locator("[data-answer=take]").waitFor();
  await again.close();
});

test("a save that cannot be done says the whole of why, and names the file the person chose", async () => {
  const { page } = await rig.open(TEXT);
  await type(page, " Sand too.");
  page.once("dialog", (dialog) => void dialog.accept("/proc/nowhere/tides.dkw"));
  await page.keyboard.press("Control+Shift+s");
  const said = page.locator("[data-refused]");
  await said.waitFor();
  assert.match(await said.innerText(), /“tides\.dkw”/);
  assert.doesNotMatch(await said.innerText(), /decker-tmp/);
  // All of it can be read: nothing is cut at the side, nor below the window.
  const cut = await said.evaluate((box) => box.scrollWidth > box.clientWidth || box.getBoundingClientRect().bottom > innerHeight);
  assert.equal(cut, false);
  await said.getByRole("button").click();
  await said.waitFor({ state: "detached" });
  await page.close();
});

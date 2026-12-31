// decker Stage from end to end, when things go wrong: the program dies before a save, or
// someone else writes the file meanwhile. The same as Write's (kit/apps/write/e2e/
// rescue.test.mjs): a presentation has a session, a thread and a page of its own.

import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { readFile, readdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { decker, sample, start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/** Adds a slide and waits until the session has it. */
async function addSlide(page, count) {
  await page.keyboard.press("Control+Shift+n");
  await until(async () => (await status(page, "slides")) === `${count} slides`, `${count} slides`);
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
}

/** The number of slides in the file. */
const inFile = async (file) => (await readFile(file, "utf8")).split("[[slides]]").length - 1;

test("the slides made without a pause are offered after the program died; dropped, the file is untouched", async () => {
  const { page, file, folder } = await rig.open();
  await addSlide(page, 4);
  // A copy is written aside every 15 seconds, and later on a busy machine; the person never stops typing meanwhile.
  const end = Date.now() + 35_000;
  while (Date.now() < end) {
    await page.keyboard.type("a");
    await page.keyboard.press("Backspace");
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  await rig.crash();
  await page.close();
  assert.equal(await inFile(file), 3, "nothing was saved");

  let again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "slides")) === "4 slides", "the slide made before the crash");
  await rig.crash();
  await again.close();

  // Not saved yet: offered again, and dropped this time.
  again = await rig.openAt(folder);
  await again.locator("[data-answer=drop]").click();
  await again.locator("[data-answer=drop]").waitFor({ state: "detached" });
  assert.equal(await status(again, "slides"), "3 slides");
  await rig.crash();
  await again.close();
  again = await rig.openAt(folder);
  assert.equal(await again.locator("[data-answer=take]").count(), 0, "it is not offered any more");
  await again.close();
  assert.equal(await inFile(file), 3);
});

test("a presentation changed outside is read again, or asked about when it changed here too", async () => {
  const { page, file } = await rig.open();
  const text = await readFile(file, "utf8");
  await writeFile(file, `${text}\n[[slides]]\nlayout = "Title and content"\n`);
  await page.getByText("Reloaded: the presentation changed on disk").waitFor();
  await until(async () => (await status(page, "slides")) === "4 slides", "the slide of the co-author");
  await page.getByRole("button", { name: "Close", exact: true }).click();

  await addSlide(page, 5);
  await writeFile(file, text);
  await page.locator("[data-question=file-changed]").waitFor();
  assert.equal(await status(page, "slides"), "5 slides", "nothing is lost before the answer");
  await page.locator("[data-answer=replace]").click();
  await until(async () => (await status(page, "saved")) === "Saved", "the presentation to be saved");
  assert.equal(await inFile(file), 5);

  await addSlide(page, 6);
  await writeFile(file, text);
  await page.locator("[data-answer=reload]").click();
  await until(async () => (await status(page, "slides")) === "3 slides", "the slides of the file");
  assert.equal(await readFile(file, "utf8"), text);
  await page.close();
});

/** Runs `decker copy` of a slide of the sample into a folder, after its first slide; gives what it says when it refuses. */
const copySlide = (to) =>
  new Promise((resolve) => {
    const env = { ...process.env, DECKER_SETTINGS_FOLDER: rig.settingsFolder };
    const command = ["copy", sample, to, "--slides", "2", "--after", "1"];
    execFile(decker, command, { env }, (error, _, said) => resolve(error ? said : ""));
  });

test("slides copied at the command line into an open folder lose nothing on either side", async () => {
  const { page, file, folder } = await rig.open();
  const notes = page.locator("[data-notes]");
  const question = page.locator("[data-question=file-changed]");
  await page.locator("[data-slide-item]").nth(2).click();
  await until(async () => (await notes.inputValue()) === "", "the notes of the third slide");
  // Typed a moment ago: neither the command nor the session knows, and the slides move. The window asks.
  await notes.click();
  await page.keyboard.type("Breathe.");
  assert.equal(await copySlide(folder), "");
  await question.waitFor();
  assert.equal(await inFile(file), 4, "the slide is in the file");
  assert.equal(await status(page, "slides"), "3 slides", "and the slides here are those the notes were typed for");
  assert.equal(await notes.inputValue(), "Breathe.");
  await page.locator("[data-answer=keep]").click();
  await page.keyboard.press("Control+s");
  await question.waitFor();
  assert.doesNotMatch(await readFile(file, "utf8"), /Breathe/, "a save asks again, and writes nothing over the slide");

  // Once the unsaved work is kept on this computer, the command leaves the folder alone.
  const kept = async () => (await readdir(join(rig.settingsFolder, "kept")).catch(() => [])).length > 0;
  await until(kept, "the recovery copy", 40_000);
  assert.match(await copySlide(folder), /has unsaved changes/);
  assert.equal(await inFile(file), 4);
  await page.locator("[data-answer=replace]").click();
  await until(async () => (await status(page, "saved")) === "Saved", "the presentation to be saved");
  assert.equal(await inFile(file), 3);
  const text = await readFile(file, "utf8");
  assert.ok(text.lastIndexOf("[[slides]]") < text.indexOf("Breathe."), "the notes are those of the third slide");
  await page.close();
});

test("a slide that comes from outside is what the notes typed next are about", async () => {
  const { page, file, folder } = await rig.open();
  const notes = page.locator("[data-notes]");
  await page.locator("[data-slide-item]").nth(2).click();
  await until(async () => (await notes.inputValue()) === "", "the notes of the third slide");
  await notes.click();
  await page.keyboard.type("Breathe.");
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the notes to be saved");
  // The keyboard is still in the notes: the session has nothing unsaved, and takes the slide in.
  assert.equal(await copySlide(folder), "");
  await until(async () => (await status(page, "slides")) === "4 slides", "the slide copied");
  await until(async () => (await notes.inputValue()) === "Start with the photograph.", "the notes of the slide shown");
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" Then wait.");
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the notes to be saved");
  const text = await readFile(file, "utf8");
  assert.equal(await inFile(file), 4);
  assert.equal(text.split("Breathe.").length, 2, "the notes typed before are where they were, once");
  assert.ok(text.indexOf("Then wait.") < text.indexOf("Breathe."));
  await page.close();
});

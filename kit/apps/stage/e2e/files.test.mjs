// decker Stage from end to end: what asks the person for a file or a folder. A browser asks for
// the path in a prompt, which the test answers; the rest is what the app does.

import assert from "node:assert/strict";
import { cp, mkdtemp, readdir, readFile, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Picks a command of the File or the Insert menu, answering the paths it asks for. */
async function choose(page, title, command, ...paths) {
  const answers = [...paths];
  const answer = (dialog) => {
    if (answers.length > 0) void dialog.accept(answers.shift());
    else void dialog.dismiss();
  };
  page.on("dialog", answer);
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
  await until(() => answers.length === 0, `${command} to ask for its paths`);
  page.off("dialog", answer);
}

/** An empty folder for what a test writes. */
const place = () => mkdtemp(join(tmpdir(), "decker-stage-files-"));

/** Waits until the window shows the presentation of this name. */
const shows = (page, name) => until(async () => (await page.title()).startsWith(`${name} — `), `"${name}" to be open`);

/** The number of elements of the slide shown. */
const count = (page) => page.locator("rect.frame[data-element]").count();

test("another presentation is made and opened from the menu, and a folder and a file are opened", async () => {
  const { page, folder } = await rig.open();
  const out = await place();
  await choose(page, "File", "newPresentation", join(out, "waves"));
  await shows(page, "waves");
  // The title of a presentation just made is typed over at once.
  await page.locator("textarea.field").waitFor({ state: "attached" });
  await until(async () => (await page.locator(".letters").count()) > 0, "the title to be selected");
  await page.keyboard.type("Long waves");
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the title to be saved");

  await choose(page, "File", "openFolder", folder);
  await until(async () => /3 slides/.test(await page.locator("[data-status=slides]").innerText()), "the sample to be open");

  await choose(page, "File", "openPresentation", join(out, "waves.dks"));
  await shows(page, "waves");
  await page.locator(".sheet img").first().waitFor();

  // One that is not there: the reason is said, and this one stays.
  await choose(page, "File", "openPresentation", join(out, "nowhere.dks"));
  await page.locator(".toast[role=alert]").waitFor();
  await shows(page, "waves");
  await page.close();
});

test("a presentation is written as pictures and as a Typst project, and read back from PowerPoint", async () => {
  const { page } = await rig.open();
  const out = await place();
  await choose(page, "File", "exportSvg", join(out, "drawings"));
  await page.locator(".question", { hasText: "drawings" }).waitFor();
  const drawings = await readdir(join(out, "drawings"));
  assert.equal(drawings.filter((name) => name.endsWith(".svg")).length, 3);

  await choose(page, "File", "exportTypst", join(out, "project"));
  await page.locator(".question", { hasText: "project" }).waitFor();
  assert.match(await readFile(join(out, "project", "main.typ"), "utf8"), /#/);

  await choose(page, "File", "exportPowerPoint", join(out, "talk.pptx"));
  await page.locator(".question", { hasText: "talk.pptx" }).waitFor();
  await choose(page, "File", "importPowerPoint", join(out, "talk.pptx"), join(out, "back"));
  await shows(page, "back");
  await page.locator(".toast[role=status]").waitFor();
  assert.match(await page.locator("[data-status=slides]").innerText(), /3 slides/);
  await page.close();
});

test("a picture and a video chosen in the Insert menu are copied beside the presentation and put on the slide", async () => {
  const { page, file, folder } = await rig.open();
  await until(async () => (await count(page)) > 0, "the elements of the slide");
  const out = await place();
  await cp(join(folder, "tank.png"), join(out, "basin.png"));
  // The start of a video: enough for what is written in the file.
  await writeFile(join(out, "swell.mp4"), Buffer.from("AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDE=", "base64"));
  const before = await count(page);

  await choose(page, "Insert", "insertPicture", join(out, "basin.png"));
  await until(async () => (await count(page)) === before + 1, "the picture on the slide");
  await choose(page, "Insert", "insertVideo", join(out, "swell.mp4"));
  await until(async () => (await count(page)) === before + 2, "the video on the slide");
  await page.keyboard.press("Control+s");
  const toml = await until(async () => {
    const text = await readFile(file, "utf8");
    return /type = "video"/.test(text) && text;
  }, "the file to be written");
  const sources = [...toml.matchAll(/source = "([^"]*(?:basin|swell)[^"]*)"/g)].map((found) => found[1]);
  assert.equal(sources.length, 2, toml);
  for (const source of sources) assert.ok((await stat(join(folder, source))).size > 0, `${source} is beside the presentation`);

  // One that is not there: nothing is added, and the reason is in the status bar.
  await choose(page, "Insert", "insertPicture", join(out, "nowhere.png"));
  await page.getByText(/nowhere\.png/).first().waitFor();
  assert.equal(await count(page), before + 2);
  await page.close();
});

test("the title of the presentation is changed beside the slide, and the file has it", async () => {
  // A file is seldom called as the talk is. (The sample's own title has italics, which a field cannot show.)
  const { page, file } = await rig.open(1, undefined, (text) => text.replace(/^title = .*$/m, 'title = "Talk 3"'));
  const fields = page.locator("[data-presentation-fields]");
  await fields.getByLabel("Title").fill("Waves over a ridge");
  await fields.getByLabel("Date").fill("May 2027");
  await fields.getByLabel("Date").press("Tab");
  await until(async () => (await fields.getByLabel("Title").inputValue()) === "Waves over a ridge", "the new title");
  await page.keyboard.press("Control+s");
  await until(async () => /^title = "Waves over a ridge"[^]*date = "May 2027"/.test(await readFile(file, "utf8")), "both in the file");
  await page.close();
});

// decker Stage from end to end: the editions of a presentation. What a slide is only in is set from
// the menu of a thumbnail; the thumbnails show a mark and the editor's numbers; the file holds the
// tags; each PDF holds its slides. An edition of one's own is made in the panel, seen, presented
// and exported.
//
// The copy of the sample has three slides: the second has two clicks (three pages in
// the talk), the others none. A new, empty slide is added after the first.

import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Where screenshots go, when asked for (`DECKER_SHOTS=/some/folder`). */
const shots = process.env.DECKER_SHOTS;

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** Says what a slide is only in from its menu. */
async function onlyIn(page, id, command) {
  await page.locator(`[data-slide-item="${id}"]`).click({ button: "right" });
  await page.locator(`[data-slide-menu] [data-command=${command}]`).click();
  await page.locator("[data-slide-menu]").waitFor({ state: "detached" });
}

/** Runs a command of a menu of the menu bar. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** How many pages a PDF has. */
const pagesOf = async (path) => ((await readFile(path, "latin1")).match(/\/Type\s*\/Page[^s]/g) ?? []).length;

test("what a slide is only in is set from the menu, marked, saved, and decides what each PDF holds", async () => {
  const { page, file } = await rig.open(shots ? 2 : 1);
  await page.locator("[data-sorter-add]").click();
  await until(async () => (await slides(page)).length === 4, "a fourth slide");
  const [, second, third, fourth] = await slides(page);

  await onlyIn(page, second, "onlyInHandout");
  await onlyIn(page, third, "onlyInTalk");
  await onlyIn(page, fourth, "slideDraft");
  for (const [id, place] of [
    [second, "handout"],
    [third, "talk"],
    [fourth, "draft"],
  ]) {
    await page.locator(`[data-slide-item="${id}"] [data-only-mark="${place}"]`).waitFor();
  }
  assert.equal(await page.locator("[data-only-mark]").count(), 3, "no mark on a slide that is everywhere");
  assert.ok((await page.locator("[data-only-mark=talk]").getAttribute("data-tip")).startsWith("Shown in Talk"));
  await page.locator(`[data-slide-item="${fourth}"].draft`).waitFor();
  // Beside a thumbnail: the number in the talk, none when the slide is not in the talk.
  // The marks show at once; the numbers come with the answer of the program.
  const numbers = async () => JSON.stringify(await page.locator("[data-slide-item] .rank").allInnerTexts());
  await until(async () => (await numbers()) === '["1","","2",""]', "the numbers in the talk");
  // The mark of a slide only in the handout carries its number in the handout.
  await until(async () => (await page.locator("[data-only-mark=handout]").innerText()).trim() === "H 1.1", "the number in the handout");
  assert.equal((await page.locator("[data-only-mark=talk]").innerText()).trim(), "T");
  // The menu shows what the slide is only in.
  await page.locator(`[data-slide-item="${third}"]`).click({ button: "right" });
  const checked = page.locator("[data-slide-menu] [data-command=onlyInTalk]");
  assert.equal(await checked.getAttribute("aria-checked"), "true");
  if (shots) {
    await mkdir(shots, { recursive: true });
    await page.locator(".sorter").screenshot({ path: join(shots, "sorter-editions.png") });
  }
  await page.keyboard.press("Escape");
  // The status bar says the same numbers of the slide shown.
  const shown = async (id) => {
    await page.locator(`[data-slide-item="${id}"]`).click();
    return page.locator("[data-status=shown]").innerText();
  };
  await until(async () => (await shown(second)) === "Handout slide 1.1", "the number of the second, between two of the talk");
  await until(async () => (await shown(third)) === "Slide 2 of 2", "the talk number of the third");
  await until(async () => (await shown(fourth)) === "Draft slide", "no number for the draft");

  // Or the handout counts its own slides.
  const numbered = page.getByRole("combobox", { name: "Handout slide numbers" });
  await numbered.selectOption("Own numbers");
  await until(async () => (await page.locator("[data-only-mark=handout]").innerText()).trim() === "H 2", "its own number");
  await until(async () => (await shown(second)) === "Handout slide 2 of 2", "the count of the handout");

  await page.keyboard.press("Control+s");
  await until(async () => {
    const toml = await readFile(file, "utf8");
    return ['only = ["talk"]', 'only = ["handout"]', 'only = ["draft"]', 'slide_numbers = "each"'].every((key) => toml.includes(key));
  }, "the keys saved");

  const out = await mkdtemp(join(tmpdir(), "decker-stage-editions-"));
  for (const [name, edition, pages, usual] of [
    ["handout.pdf", "handout", "Slides", "handout"],
    ["talk.pdf", "talk", "Clicks", "talk"],
    ["everything.pdf", "all", "Slides", "handout"],
  ]) {
    const path = join(out, name);
    page.once("dialog", (dialog) => dialog.accept(path));
    await menu(page, "File", "exportPdf");
    const box = page.locator("[data-pdf-dialog]");
    await box.locator('[data-field="slide-pages"]').selectOption(pages);
    // The edition follows the pages until one is chosen.
    const chosen = box.locator('[data-field="edition"]');
    await until(async () => (await chosen.inputValue()) === usual, `the usual edition of ${name}`);
    if (edition !== usual) await chosen.selectOption(edition);
    await box.getByRole("button", { name: "Export…" }).click();
    await until(() => stat(path).then((found) => found.size > 0, () => false), `${name} to be written`, 20000);
    await page.locator(".question", { hasText: path }).getByRole("button", { name: "Close" }).click();
  }
  // The new slide goes after the first. The handout: slides 1 and the new one. The talk:
  // slide 1, and the sample's second at its three clicks.
  assert.equal(await pagesOf(join(out, "handout.pdf")), 2);
  assert.equal(await pagesOf(join(out, "talk.pdf")), 4);
  assert.equal(await pagesOf(join(out, "everything.pdf")), 4);
  await page.close();
});

test("the talk and the handout are exported at once, each in its file", async () => {
  const { page } = await rig.open();
  const out = await mkdtemp(join(tmpdir(), "decker-stage-editions-"));
  page.once("dialog", (dialog) => dialog.accept(join(out, "tides.pdf")));
  await menu(page, "File", "exportPdf");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator('[data-field="edition"]').selectOption({ label: "All editions" });
  assert.equal(await box.getByRole("checkbox", { name: "Every slide" }).isChecked(), false, "nobody is given the drafts");
  await box.getByRole("button", { name: "Export…" }).click();
  // The folder as it is written everywhere else, and the files by their names.
  await page.getByText(`Exported 2 files to the folder ${out} (tides - Talk.pdf, tides - Handout.pdf)`).waitFor();
  assert.deepEqual((await readdir(out)).sort(), ["tides - Handout.pdf", "tides - Talk.pdf"]);
  assert.ok((await pagesOf(join(out, "tides - Talk.pdf"))) > 0);
  await page.close();
});

test("an edition added is named at once, however late the presentation gives it back", async () => {
  const { page } = await rig.open(1, (made) => lateMessages(made, '"type":"SlideDelta"'));
  const [first] = await slides(page);
  await page.locator(`[data-slide-item="${first}"]`).click();
  const editions = page.locator("[data-field=editions]");
  await editions.getByRole("button", { name: "Add edition" }).click();
  const name = editions.locator("[data-edition-name]");
  await until(() => name.last().evaluate((field) => field === document.activeElement), "the cursor in Name");
  await page.close();
});

test("the slide's inspector offers the talk, the handout and the draft, and a copy leaves out what the edition seen has not", async () => {
  const { page } = await rig.open();
  const [first, second] = await slides(page);
  await page.locator(`[data-slide-item="${first}"]`).click();
  const tag = (name) => page.locator("[data-slide-panel]").getByRole("button", { name, exact: true });
  await tag("Handout").click();
  await page.locator(`[data-slide-item="${first}"] [data-only-mark=handout]`).waitFor();
  assert.equal(await tag("Handout").getAttribute("aria-pressed"), "true");
  await tag("Draft").click();
  await page.locator(`[data-slide-item="${first}"] [data-only-mark=draft]`).waitFor();
  assert.equal(await tag("Handout").getAttribute("aria-pressed"), "false", "a draft is in no edition");

  await menu(page, "View", "viewEdition");
  await page.getByRole("menu", { name: "Edition" }).getByText("Talk", { exact: true }).click();
  await page.locator(`[data-slide-item="${first}"].out`).waitFor();
  await page.locator(`[data-slide-item="${first}"]`).click();
  await page.locator(`[data-slide-item="${second}"]`).click({ modifiers: ["Shift"] });
  await page.keyboard.press("Control+c");
  await page.getByText("Copied without 1 slide that this edition leaves out").waitFor();
  await page.close();
});

test("an edition of one's own is named in the panel, dims the other slides, is presented and exported", async () => {
  const { page, file } = await rig.open();
  const [first, second, third] = await slides(page);
  await page.locator(`[data-slide-item="${first}"]`).click();
  const editions = page.locator("[data-field=editions]");
  await editions.getByRole("button", { name: "Add edition" }).click();
  await page.keyboard.type("Short version");
  await page.keyboard.press("Tab");
  await until(async () => (await editions.getByLabel("Shows tags").inputValue()) === "short-version", "the tag that follows from the name");

  // The second slide is in the talk and the handout only, the third in the short version only.
  const only = page.locator("[data-field=only]");
  await page.locator(`[data-slide-item="${second}"]`).click();
  await menu(page, "Slide", "onlyIn");
  await until(() => only.evaluate((field) => field === document.activeElement), "the keyboard in the field");
  await page.keyboard.type("talk handout");
  await page.keyboard.press("Enter");
  await page.locator(`[data-slide-item="${third}"]`).click();
  // The field is that of the third slide once it is empty: a word typed before that is for the second.
  await until(async () => (await only.inputValue()) === "", "the field of the third slide");
  await only.fill("short-version");
  await only.press("Enter");
  const mark = page.locator(`[data-slide-item="${third}"] [data-only-mark=short-version]`);
  await until(async () => (await mark.innerText()).trim() === "short-version", "the tag on the thumbnail");
  await until(async () => (await page.locator("[data-status=shown]").innerText()) === "Shown in short-version", "the status of the slide");

  const pale = () => page.locator("[data-slide-item].out").evaluateAll((items) => items.map((item) => item.dataset.slideItem));
  const see = async (name) => {
    await menu(page, "View", "viewEdition");
    await page.getByRole("menu", { name: "Edition" }).getByText(name, { exact: true }).click();
  };
  await see("Talk");
  await until(async () => (await pale()).join() === third, "the slide out of the talk dimmed");
  await see("Short version");
  await until(async () => (await pale()).join() === second, "the slide out of the short version dimmed");

  // Presenting shows the edition seen.
  await menu(page, "File", "present");
  const shown = page.locator("[data-present]");
  const moment = async (id) => until(async () => (await shown.getAttribute("data-moment")) === `${id}:0`, `the slide ${id} presented`);
  await moment(third);
  await page.keyboard.press("Home");
  await moment(first);
  await page.keyboard.press("ArrowRight");
  await moment(third);
  await until(() => shown.locator("img").count(), "its picture");
  await page.keyboard.press("Escape");

  const out = await mkdtemp(join(tmpdir(), "decker-stage-editions-"));
  const pdf = join(out, "short.pdf");
  page.once("dialog", (dialog) => dialog.accept(pdf));
  await menu(page, "File", "exportPdf");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator('[data-field="edition"]').selectOption({ label: "Short version" });
  await box.getByRole("button", { name: "Export…" }).click();
  await until(() => stat(pdf).then((found) => found.size > 0, () => false), "the PDF", 20000);
  assert.equal(await pagesOf(pdf), 2);
  await page.locator(".question", { hasText: pdf }).getByRole("button", { name: "Close" }).click();

  const pictures = join(out, "png");
  await menu(page, "File", "exportPng");
  const asked = page.locator("[data-edition-box]");
  await asked.locator("select").selectOption("Talk");
  page.once("dialog", (dialog) => dialog.accept(pictures));
  await asked.getByRole("button", { name: "Export…" }).click();
  await until(() => readdir(pictures).then((names) => names.length > 0, () => false), "the pictures", 20000);

  // The tag gets another name on the slide and in the edition.
  await page.locator(`[data-slide-item="${third}"]`).click();
  const name = page.locator("[data-tag=short-version]").getByLabel("Tag");
  await name.fill("brief");
  await name.press("Enter");
  await page.locator(`[data-slide-item="${third}"] [data-only-mark=brief]`).waitFor();
  assert.equal(await editions.getByLabel("Shows tags").inputValue(), "brief");

  await page.keyboard.press("Control+s");
  await until(async () => {
    const toml = await readFile(file, "utf8");
    return ["[editions.short-version]", 'only = ["brief"]', 'only = ["talk", "handout"]'].every((words) => toml.includes(words));
  }, "the edition saved");
  await page.close();
});

test("a PowerPoint file is the talk; a draft is only in it when every slide is asked for", async () => {
  const { page } = await rig.open(1);
  await until(async () => (await slides(page)).length === 3, "the slides");
  await onlyIn(page, (await slides(page))[2], "slideDraft");
  const out = await mkdtemp(join(tmpdir(), "decker-stage-powerpoint-"));
  const names = async (edition) => {
    const file = join(out, `${edition}.pptx`);
    await menu(page, "File", "exportPowerPoint");
    const asked = page.locator("[data-edition-box]");
    assert.equal(await asked.locator("select").inputValue(), "talk");
    await asked.locator("select").selectOption(edition);
    page.once("dialog", (dialog) => dialog.accept(file));
    await asked.getByRole("button", { name: "Export…" }).click();
    await until(() => stat(file).then((found) => found.size > 0, () => false), "the file", 20000);
    await page.locator(".question", { hasText: file }).getByRole("button", { name: "Close" }).click();
    // The names of the files of an archive are plain letters in it.
    const parts = (await readFile(file, "latin1")).match(/ppt\/slides\/slide\d+\.xml/g) ?? [];
    return new Set(parts).size;
  };
  assert.deepEqual([await names("talk"), await names("all")], [2, 3]);
  await page.close();
});

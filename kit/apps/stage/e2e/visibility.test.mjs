// decker Stage from end to end: a slide's visibility. Each value is set from the menu of
// a thumbnail; the thumbnails show a mark and the editor's numbers; the file holds the
// key; the PDF of the handout and the PDF of the talk hold the slides of each.
//
// The copy of the sample has three slides: the second has two clicks (three pages in
// the talk), the others none. A new, empty slide is added after the first.

import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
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

/** Sets the visibility of a slide from its menu. */
async function setVisibility(page, id, command) {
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

test("each visibility is set from the menu, marked, saved, and decides what each PDF holds", async () => {
  const { page, file } = await rig.open(shots ? 2 : 1);
  await page.locator("[data-sorter-add]").click();
  await until(async () => (await slides(page)).length === 4, "a fourth slide");
  const [, second, third, fourth] = await slides(page);

  await setVisibility(page, second, "visibilityHandoutOnly");
  await setVisibility(page, third, "visibilityTalkOnly");
  await setVisibility(page, fourth, "visibilityDraft");
  for (const [id, visibility] of [
    [second, "HandoutOnly"],
    [third, "TalkOnly"],
    [fourth, "Draft"],
  ]) {
    await page.locator(`[data-slide-item="${id}"] [data-visibility-mark="${visibility}"]`).waitFor();
  }
  assert.equal(await page.locator("[data-visibility-mark]").count(), 3, "no mark on a slide shown everywhere");
  assert.ok((await page.locator("[data-visibility-mark=TalkOnly]").getAttribute("data-tip")).startsWith("Talk only"));
  await page.locator(`[data-slide-item="${fourth}"].draft`).waitFor();
  // Beside a thumbnail: the number in the talk, none when the slide is not in the talk.
  const numbers = await page.locator("[data-slide-item] .rank").allInnerTexts();
  assert.deepEqual(numbers, ["1", "", "2", ""]);
  // The mark of a slide only in the handout carries its number in the handout.
  assert.equal((await page.locator("[data-visibility-mark=HandoutOnly]").innerText()).trim(), "H 1.1");
  assert.equal((await page.locator("[data-visibility-mark=TalkOnly]").innerText()).trim(), "T");
  // The menu shows which visibility the slide has.
  await page.locator(`[data-slide-item="${third}"]`).click({ button: "right" });
  const checked = page.locator("[data-slide-menu] [data-command=visibilityTalkOnly]");
  assert.equal(await checked.getAttribute("aria-checked"), "true");
  if (shots) {
    await mkdir(shots, { recursive: true });
    await page.locator(".sorter").screenshot({ path: join(shots, "sorter-visibility.png") });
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
  await until(async () => (await page.locator("[data-visibility-mark=HandoutOnly]").innerText()).trim() === "H 2", "its own number");
  await until(async () => (await shown(second)) === "Handout slide 2 of 2", "the count of the handout");

  await page.keyboard.press("Control+s");
  await until(async () => {
    const toml = await readFile(file, "utf8");
    return ['visibility = "talk"', 'visibility = "handout"', 'visibility = "draft"', 'slide_numbers = "each"'].every((key) => toml.includes(key));
  }, "the keys saved");

  const out = await mkdtemp(join(tmpdir(), "decker-stage-visibility-"));
  for (const [command, name, slides] of [
    ["exportPdf", "handout.pdf", "Handout"],
    ["exportPdf", "talk.pdf", "Talk"],
    ["exportPdf", "everything.pdf", "Everything"],
  ]) {
    const path = join(out, name);
    page.once("dialog", (dialog) => dialog.accept(path));
    await menu(page, "File", command);
    if (slides) {
      const box = page.locator("[data-pdf-dialog]");
      await box.locator('[data-field="slides"]').selectOption(slides);
      await box.getByRole("button", { name: "Export…" }).click();
    }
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

test("the slide's inspector offers the four visibilities", async () => {
  const { page } = await rig.open();
  const [first] = await slides(page);
  await page.locator(`[data-slide-item="${first}"]`).click();
  const field = page.getByLabel("Visibility");
  await field.waitFor();
  const options = await field.locator("option").allInnerTexts();
  assert.deepEqual(options, ["Talk and handout", "Talk only", "Handout only", "Draft"]);
  await field.selectOption({ label: "Handout only" });
  await page.locator(`[data-slide-item="${first}"] [data-visibility-mark=HandoutOnly]`).waitFor();
  await page.close();
});

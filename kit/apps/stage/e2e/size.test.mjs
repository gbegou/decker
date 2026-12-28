// The size of the slides, in the panel of decker Stage: chosen by name or typed, what is on the
// slides goes along, and one step of undo takes it back.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { SEEN, slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Saves until the file says something, and gives its text. */
const saved = (page, file, pattern) =>
  until(async () => {
    await page.keyboard.press("Control+s");
    const text = await readFile(file, "utf8");
    return pattern.test(text) && text;
  }, `${pattern} in the file`);

/** The first rectangle the file gives an element of a slide. */
const firstRect = (text) => /\[\[slides\.elements\]\][^[]*rect = \[([^\]]*)\]/.exec(text)[1].split(",").map(Number);

test("a size chosen by name scales what is on the slides, and one undo takes it back", async () => {
  const { page, file } = await rig.open();
  const rect = firstRect(await readFile(file, "utf8"));
  const [x, , width] = rect;
  const sizes = page.getByRole("combobox", { name: "Slide size" });
  await sizes.selectOption({ label: "Standard (4:3)" });
  const narrow = await saved(page, file, /width = 720/);
  const [toX, , toWidth] = firstRect(narrow);
  assert.ok(Math.abs(toX - x * 0.75) < 0.1 && Math.abs(toWidth - width * 0.75) < 0.1, `${toX}, ${toWidth}`);
  const image = await page.locator("main .sheet img").first().boundingBox();
  assert.ok(Math.abs(image.width / image.height - 4 / 3) < 0.02, "the slide shown is 4:3");
  await page.locator('[data-command="undo"]').first().click();
  await until(async () => (await sizes.inputValue()) === "wide", "the size of before");
  assert.deepEqual(firstRect(await saved(page, file, /width = 960/)).map(Math.round), rect.map(Math.round));
  await page.close();
});

test("a width and a height typed are sent together, and a size no slide can have is refused", async () => {
  const { page, file } = await rig.open();
  const size = page.locator("[data-slide-size]");
  await size.getByLabel("Width").fill("1920");
  await page.keyboard.press("Tab");
  await page.keyboard.type("1200");
  await page.locator("[data-resize-slides]").click();
  const [x] = firstRect(await saved(page, file, /width = 1920[^[]*height = 1200|height = 1200[^[]*width = 1920/));
  // Twice as large: not once for the width, and again for the height.
  assert.ok(x > 80, `${x}`);
  await until(async () => (await size.getAttribute("data-slide-size")) === "custom", "a size without a name");
  await size.getByLabel("Width").fill("5");
  await page.keyboard.press("Enter");
  await page.getByText("A slide is 24 to 14,400 points wide, and as high.").waitFor();
  assert.match(await readFile(file, "utf8"), /1920/);
  await page.close();
});

test("a size being typed stays while the answers to the changes before arrive, and is refused with its reason", async () => {
  const { page, file } = await rig.open(1, slowly);
  const [size, whole] = [page.locator("[data-slide-size]"), page.locator("[data-presentation-fields]")];
  // The answer to another field, then the one to the size asked for a moment before.
  await whole.getByLabel("Date").fill("2026");
  await size.getByLabel("Width").fill("1920");
  await page.waitForTimeout(SEEN);
  assert.equal(await size.getByLabel("Width").inputValue(), "1920");
  await page.keyboard.press("Enter");
  await size.getByLabel("Width").fill("5");
  await until(async () => (await size.getAttribute("data-slide-size")) === "custom", "the size asked for");
  await page.waitForTimeout(SEEN);
  assert.equal(await size.getByLabel("Width").inputValue(), "5");
  await page.keyboard.press("Enter");
  await page.getByText("A slide is 24 to 14,400 points wide, and as high.").waitFor();
  // What was refused can be put right where it was typed; a size chosen or undone takes its place.
  await size.getByLabel("Width").fill("1200");
  await page.keyboard.press("Enter");
  await saved(page, file, /width = 1200/);
  await page.locator('[data-command="undo"]').first().click();
  await until(async () => (await size.getByLabel("Width").inputValue()) === "1920", "the width of before");
  await page.close();
});

test("a size chosen and taken back at once, before any answer, is one step each way", async () => {
  const { page, file } = await rig.open(1, slowly);
  const [sizes, date] = [page.getByRole("combobox", { name: "Slide size" }), page.locator("[data-presentation-fields]").getByLabel("Date")];
  await date.fill("2026");
  const before = await saved(page, file, /^date = "2026"$/m);
  // A change just before it, which the undo of the size leaves alone.
  await date.fill("2027");
  await page.keyboard.press("Tab");
  await sizes.selectOption({ label: "Standard (4:3)" });
  await page.locator("[data-slide-item]").first().click();
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+s");
  await until(async () => /^date = "2027"$/m.test(await readFile(file, "utf8")), "the date in the file");
  await page.waitForTimeout(SEEN);
  assert.equal(await sizes.inputValue(), "wide");
  assert.equal(await readFile(file, "utf8"), before.replace('date = "2026"', 'date = "2027"'));
  await page.keyboard.press("Control+Shift+z");
  await until(async () => (await sizes.inputValue()) === "standard", "the size once more");
  await saved(page, file, /width = 720/);
  await page.close();
});

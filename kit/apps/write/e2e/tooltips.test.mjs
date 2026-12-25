// The tooltips of the windows (ui/src/tooltip): the name and the shortcut of a control, shown by
// decker and not by the browser, with the pointer and with the keyboard.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The box of the first element found. */
const box = (locator) => locator.first().boundingBox();

test("a button says its name and its shortcut after a moment, and stops when the person does something", async () => {
  const { page } = await rig.open(TEXT);
  const tip = page.getByRole("tooltip");
  const bold = page.locator("[data-command=bold]");
  await bold.hover();
  assert.equal(await tip.count(), 0, "not at once");
  await tip.waitFor();
  assert.equal(await tip.innerText(), "Bold (Ctrl+B)");
  const [button, shown] = [await box(bold), await box(tip)];
  assert.ok(shown.y >= button.y + button.height, "it does not cover the button");

  // The next one shows at once, for who reads along the bar.
  await page.locator("[data-command=italic]").hover();
  await until(async () => (await tip.count()) === 1 && (await tip.innerText()) === "Italic (Ctrl+I)", "the next tooltip", 450);
  await page.mouse.down();
  await until(async () => (await tip.count()) === 0, "the tooltip to go with a click");
  await page.mouse.up();

  // A button that cannot be pressed says what it is too.
  const undo = page.locator("[data-command=redo]");
  assert.equal(await undo.isDisabled(), true);
  await undo.hover({ force: true });
  await until(async () => (await tip.count()) === 1 && /^Redo \(/.test(await tip.innerText()), "the tooltip of a greyed button");
  await page.keyboard.press("a");
  assert.equal(await tip.count(), 0, "a key takes it away");
  await page.close();
});

test("an entry of a menu is explained at its side, and only when its name does not tell enough", async () => {
  const { page } = await rig.open(TEXT);
  const tip = page.getByRole("tooltip");
  await page.getByRole("menuitem", { name: "File", exact: true }).first().click();
  await page.locator("[data-menu-command=save]").hover();
  await page.waitForTimeout(800);
  assert.equal(await tip.count(), 0, "Save needs no explanation");
  const folder = page.locator("[data-menu-command=saveAsFolder]");
  await folder.hover();
  await tip.waitFor();
  assert.match(await tip.innerText(), /^Save a copy as a folder/);
  const [entry, shown] = [await box(folder), await box(tip)];
  assert.ok(shown.x >= entry.x + entry.width, "the next entries stay in sight");
  // What reads the screen aloud is told it as the description of the entry.
  assert.equal(await folder.getAttribute("aria-describedby"), await tip.getAttribute("id"));
  await page.close();
});

test("a button the keyboard comes to has its tooltip, and Escape takes it away", async () => {
  const { page } = await rig.open(TEXT);
  await page.keyboard.press("Control+f");
  await page.getByRole("searchbox").or(page.locator("[data-pane=find] input, .find input")).first().waitFor();
  // The keyboard moved last: that is what tells the browser to show where it is.
  await page.keyboard.press("Tab");
  await page.locator("button[data-tip]").last().focus();
  // A button out of sight is scrolled to: its tooltip shows all the same.
  await page.evaluate(() => document.querySelector("main, body > *").dispatchEvent(new Event("scroll")));
  const tip = page.getByRole("tooltip");
  await tip.waitFor();
  assert.equal(await tip.innerText(), (await page.locator("button[data-tip]").last().getAttribute("data-tip")).trim());
  await page.keyboard.press("Escape");
  assert.equal(await tip.count(), 0);
  await page.close();
});

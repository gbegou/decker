// The outline of decker Write: it shows the section one is in, and is gone through with the keyboard.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu, save } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = "# Theory\n\nLong.\n\n## Waves\n\nHigh.\n\n# Tank\n\nDeep.\n";
/** The row with the keyboard, or what else has it. */
const focused = (page) => page.evaluate(() => (document.activeElement.closest("[data-pane=outline]") ? document.activeElement.innerText.trim() : document.activeElement.tagName));
/** The rows marked as the section of the caret. */
const here = (page) => page.locator("[data-pane=outline] [aria-current=location]").allInnerTexts();

test("the section of the caret is marked, and the arrow keys go from row to row", async () => {
  const { page } = await rig.open(TEXT);
  const row = (name) => page.locator("[data-pane=outline]").getByRole("button", { name });
  await until(async () => (await here(page)).join() === "Theory", "the first section to be marked");
  await row("Waves").click();
  await page.keyboard.press("ArrowDown");
  await until(async () => (await here(page)).join() === "Waves", "the mark to follow");

  // One stop of Tab, at the section one is in.
  assert.equal(await page.locator("[data-pane=outline] [tabindex='0']").count(), 1);
  await row("Waves").focus();
  await page.keyboard.press("ArrowDown");
  assert.equal(await focused(page), "Tank");
  await page.keyboard.press("ArrowDown");
  assert.equal(await focused(page), "Tank", "it stops at the end");
  await page.keyboard.press("Home");
  assert.equal(await focused(page), "Theory");
  // Its menu gives the keyboard back.
  await row("Theory").click({ button: "right" });
  await page.getByRole("menu", { name: "Theory" }).waitFor();
  await page.keyboard.press("Escape");
  await until(async () => (await focused(page)) === "Theory", "the row to have the keyboard again");
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await until(async () => (await here(page)).join() === "Tank", "the section chosen");
  await page.close();
});

test("the heading one goes to is near the top of the view, with its section below it", async () => {
  const section = (name) => `# ${name}\n\n${"The water is deep and the tide is slow. ".repeat(60)}\n\n`;
  const { page } = await rig.open(["One", "Two", "Three", "Four", "Five", "Six"].map(section).join(""));
  const row = (name) => page.locator("[data-pane=outline]").getByRole("button", { name });
  /** How far the caret is under the top of the pages, in pixels. */
  const depth = () =>
    page.evaluate(() => {
      const caret = document.querySelector(".sheet .caret")?.getBoundingClientRect();
      return caret ? caret.top - document.querySelector(".area").getBoundingClientRect().top : null;
    });
  for (const name of ["Four", "Two"]) {
    await row(name).click();
    await until(async () => (await here(page)).join() === name, "the caret in the section");
    await until(async () => Math.abs((await depth()) - 40) < 12, `${name} near the top`);
  }
  // Again, once the pages were scrolled away from it.
  await page.locator(".area").evaluate((area) => (area.scrollTop += 2000));
  await row("Two").click();
  await until(async () => Math.abs((await depth()) - 40) < 12, "the heading to come back");
  await page.close();
});

test("the chapter of the caret opens alone from the Edit menu once it is in a file", async () => {
  const { page } = await rig.open(TEXT);
  await page.locator("[data-pane=outline]").getByRole("button", { name: "Waves" }).click();
  await until(async () => (await here(page)).join() === "Waves", "the caret in the section");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const command = page.locator("[data-menu-command=openChapter]");
  assert.equal(await command.isDisabled(), true);
  const kept = page.locator("[data-menu-command=chaptersInFiles]");
  assert.deepEqual([await kept.getAttribute("role"), await kept.getAttribute("aria-checked")], ["menuitemcheckbox", "false"]);
  await kept.click();
  await save(page);
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  assert.equal(await kept.getAttribute("aria-checked"), "true");
  const [chapter] = await Promise.all([page.waitForEvent("popup"), command.click()]);
  await chapter.waitForSelector(".sheet img");
  assert.match(await chapter.locator("[data-chapter-alone]").innerText(), /chapters\/theory\.md/);
  await chapter.close();
  await page.close();
});

test("a new document gets the title that is typed when its panel opens", async () => {
  const { page, file } = await rig.open('+++\ntitle = "thesis"\n+++\n\nOne.\n');
  await menu(page, "View", "toggleDocument");
  const title = page.locator("[data-title-part=Title]");
  await until(() => title.evaluate((field) => field === document.activeElement).catch(() => false), "the field");
  await page.keyboard.type("Tides");
  await page.keyboard.press("Enter");
  await save(page);
  assert.match(await readFile(file, "utf8"), /title = "Tides"/);
  await page.close();
});

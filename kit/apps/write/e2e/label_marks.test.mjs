// decker Write from end to end: the labels in the margin of the pages (View, Show labels).

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = `# Waves {#sec:waves}

The tide[]{.index entry="tide"} rises, see @eq:energy.

$$ E = m c^2 $$ {#eq:energy}

$$ a = b $$
`;

const marks = (page) => page.locator("[data-label-mark]");
/** The value of the field that has the keyboard. */
const field = (page) => page.evaluate(() => document.activeElement?.value ?? "");

async function shown(rig) {
  const opened = await rig.open(TEXT);
  await opened.page.getByRole("menuitem", { name: "View", exact: true }).click();
  await opened.page.locator("[data-menu-command=showLabels]").click();
  await until(async () => (await marks(opened.page).count()) === 3, "the labels");
  return opened;
}

test("what has a label has it in the margin, and what has none shows nothing", async () => {
  const { page } = await shown(rig);
  assert.deepEqual(await marks(page).allInnerTexts(), ["sec:waves", "tide", "eq:energy"]);
  const sheet = await page.locator(".sheet").first().boundingBox();
  for (const mark of await marks(page).all()) {
    const box = await mark.boundingBox();
    assert.ok(box.x >= sheet.x && box.x + box.width < sheet.x + sheet.width * 0.2, "it is in the margin");
  }
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=showLabels]").click();
  await until(async () => (await marks(page).count()) === 0, "no labels");
  await page.close();
});

test("a click on a label opens its field; renaming it there changes the margin and the references", async () => {
  const { page, file } = await shown(rig);
  await page.locator("[data-label-mark='eq:energy']").click();
  await until(async () => (await field(page)) === "eq:energy", "the field of the label to have the keyboard");
  await page.keyboard.type("eq:mass");
  await page.keyboard.press("Enter");
  await page.locator("[data-label-mark='eq:mass']").waitFor();
  await savedMatching(page, file, /see @eq:mass\.[^]*\{#eq:mass\}/);
  // A heading, whose panel shows for the caret too.
  await page.locator("[data-label-mark='sec:waves']").click();
  await until(async () => (await field(page)) === "sec:waves", "the field of the section");
  await page.close();
});

test("a click on an index entry opens its field", async () => {
  const { page } = await shown(rig);
  await page.locator("[data-label-mark=tide]").click();
  await until(async () => (await field(page)) === "tide", "the field of the entry");
  await page.close();
});

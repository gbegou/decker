// decker Write from end to end: going on where a document was left. It opens at its start, with a
// line that offers the section it was left in, until the person does something else.

import assert from "node:assert/strict";
import { readdir } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Sections enough to be far from the first page. */
const TEXT = Array.from({ length: 12 }, (_, n) => `# Section ${n + 1}\n\n${"The tide moves water. ".repeat(120)}\n`).join("\n");

const line = (page) => page.locator("[data-pane=continue]");
const offered = (page) => line(page).getByRole("button", { name: "Continue at Section 9", exact: true });
const top = (page) => page.locator(".area").evaluate((area) => area.scrollTop);

/** Closes the document and opens it again from the start screen. */
async function again(page, folder) {
  await page.keyboard.press("Control+w");
  await page.locator("button.recent", { hasText: folder.split("/").at(-1) }).click();
  await page.waitForSelector(".sheet img");
}

/** Opens the document, goes to its ninth section, and opens it again. */
async function left() {
  const { page, folder } = await rig.open(TEXT);
  await page.locator("[data-pane=outline]").getByText("Section 9").click();
  await until(async () => (await top(page)) > 1000, "the ninth section");
  assert.equal(await line(page).count(), 0, "a document opened for the first time offers nothing");
  await again(page, folder);
  await offered(page).waitFor();
  return { page, folder };
}

test("a document offers the section it was left in, and a click goes there", async () => {
  const { page, folder } = await left();
  assert.equal(await top(page), 0, "it opens at its start all the same");
  assert.deepEqual(await readdir(folder), ["document.md"], "the place is not in the document");
  await offered(page).click();
  await until(async () => (await top(page)) > 1000, "the ninth section");
  assert.equal(await line(page).count(), 0);
  await until(() => page.locator(".sheet .caret").isVisible(), "the caret there");
  await page.close();
});

test("the offer goes away on the first key and on the first scroll, and moves nothing", async () => {
  const { page, folder } = await left();
  const place = () => page.locator(".sheet").first().boundingBox();
  const before = await place();
  // A key held alone is no work yet.
  await page.keyboard.press("Shift");
  assert.equal(await line(page).count(), 1);
  await page.keyboard.press("ArrowRight");
  await until(async () => (await line(page).count()) === 0, "the line to go on a key");
  assert.deepEqual(await place(), before);

  // Nobody went further than the start: the place is still the one of before.
  await again(page, folder);
  await offered(page).waitFor();
  await page.locator(".area").hover();
  await page.mouse.wheel(0, 300);
  await until(async () => (await line(page).count()) === 0, "the line to go on a scroll");
  await page.close();
});

test("a thesis opens at its title page, though its first block is the table of contents some pages on", async () => {
  const front = '+++\ntitle = "Tides"\n[layout]\nbase = "Thesis"\nbase_version = 1\n+++\n\n::: {.contents}\n:::\n\n';
  const { page, folder } = await rig.open(front + TEXT);
  await page.locator("[data-pane=outline]").getByText("Section 9").click();
  await until(async () => (await top(page)) > 1000, "the ninth section");
  await again(page, folder);
  await offered(page).waitFor();
  await page.waitForTimeout(500);
  assert.equal(await top(page), 0);
  // The first key goes from the contents, which are brought in sight.
  await page.keyboard.press("ArrowDown");
  await until(async () => (await top(page)) > 100, "the caret in sight");
  await page.close();
});

test("the offer is taken without a mouse", async () => {
  const { page } = await left();
  await page.keyboard.press("Shift+F6");
  await until(() => offered(page).evaluate((button) => button === document.activeElement), "the keyboard in the line");
  await page.keyboard.press("Enter");
  await until(async () => (await top(page)) > 1000, "the ninth section");
  await page.close();
});

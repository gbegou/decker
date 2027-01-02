// decker Write from end to end, the pictures of the pages: each is made for the size the pages are shown at, at every
// zoom, and a file replaced on the disk shows at once.

import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { isFitted, pictureIn } from "../../ui/e2e/pictures.mjs";
import { png } from "../../ui/smoke/person.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** A document whose picture is half as wide as the lines, 453.5 points of an A4 page of 595.3. */
const TEXT = "# Waves\n\n![The tank](tank.png){width=50%}\n\nAfter the picture.\n";
const PART = 453.54 / 2 / 595.28;

/** Waits until the picture is made for its size on the page; what it is then. */
async function fitted(page, what) {
  const image = page.locator(".sheet .drawing img").first();
  const say = async () => JSON.stringify(await pictureIn(image).catch(String));
  // A picture that is replaced while it is read is looked at again.
  await until(() => isFitted(image, PART).catch(() => false), `a picture made for ${what}`).catch(async (error) => {
    throw new Error(`${error.message}: ${await say()}, drawn on ${PART} of the page`);
  });
  return pictureIn(image);
}

test("the pictures of the pages are made for the zoom, and stay with what is typed", async () => {
  const { page } = await rig.open(TEXT, { "tank.png": png(3000, 1875) });
  await fitted(page, "the first zoom");
  for (const command of ["zoomIn", "zoomIn", "zoomIn", "zoomOut", "zoomOut", "zoomOut", "zoomOut", "zoomOut"]) {
    await page.locator(`[data-command=${command}]`).first().click();
    await fitted(page, `the page after ${command}`);
  }
  // A page that changes comes with a picture of the same size.
  await page.locator(".sheet").first().click({ position: { x: 300, y: 60 } });
  const words = () => page.locator("[data-status=words]").innerText();
  const before = await words();
  await page.keyboard.type("Tides and ");
  await until(async () => (await words()) !== before, "the words typed");
  await fitted(page, "the page typed in");
  await page.close();
});

test("a picture replaced on the disk shows at once on the pages", async () => {
  const { page, folder } = await rig.open(TEXT, { "tank.png": png(1200, 750) });
  await fitted(page, "the first zoom");
  const image = page.locator(".sheet .drawing img").first();
  const drawn = () => image.evaluate(async (img) => (await fetch(img.src)).text()).catch(() => null);
  const before = await drawn();
  // Another program writes the file: nothing is done in the window.
  await writeFile(join(folder, "tank.png"), png(1200, 750, [30, 160, 60]));
  await until(async () => ![null, before].includes(await drawn()), "the new picture on the page");
  await page.close();
});

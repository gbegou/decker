// decker Stage from end to end, in the sorter: the menu of a slide, opened by a right
// click on its thumbnail or by its "⋯" button, duplicates, drafts and deletes it, and
// adds a slide after it with a chosen layout.
//
// Every test opens a fresh copy of the sample presentation: three slides, and the
// layouts "Title and content" and "Title slide".

import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { isFitted } from "../../ui/e2e/pictures.mjs";
import { png } from "../../ui/smoke/person.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** Waits until the sorter holds that many slides, and gives their ids. */
async function count(page, wanted) {
  await until(async () => (await slides(page)).length === wanted, `${wanted} slides in the sorter`);
  return slides(page);
}

/** Opens the menu of a slide by a right click on its thumbnail. */
async function rightClick(page, id) {
  await page.locator(`[data-slide-item="${id}"]`).click({ button: "right" });
  await page.locator("[data-slide-menu]").waitFor();
}

test("the menu of a slide duplicates, drafts and deletes it", async () => {
  const { page } = await rig.open();
  const [first, second] = await count(page, 3);

  await rightClick(page, second);
  await page.locator("[data-slide-menu] [data-command=duplicateSlide]").click();
  await page.locator("[data-slide-menu]").waitFor({ state: "detached" });
  const four = await count(page, 4);
  assert.equal(four[1], second, "the copy comes after the slide");

  await rightClick(page, first);
  await page.locator("[data-slide-menu] [data-command=slideDraft]").click();
  await page.locator(`[data-slide-item="${first}"].draft`).waitFor();
  // Its menu now says it is a draft; choosing again brings it back.
  await rightClick(page, first);
  assert.equal(await page.locator("[data-slide-menu] [data-command=slideDraft]").getAttribute("aria-checked"), "true");
  await page.keyboard.press("Escape");
  await page.locator("[data-slide-menu]").waitFor({ state: "detached" });

  await page.locator(`[data-slide-item="${four[2]}"]`).hover();
  await page.locator(`[data-slide-menu-button="${four[2]}"]`).click();
  await page.locator("[data-slide-menu] [data-command=deleteSlide]").click();
  const three = await count(page, 3);
  assert.ok(!three.includes(four[2]));
});

test("the menu of a slide adds one after it with the layout chosen", async () => {
  const { page, file } = await rig.open();
  const before = await count(page, 3);
  await rightClick(page, before[0]);
  await page.locator('[data-slide-menu] [data-new-slide-layout="Title slide"]').click();
  const now = await count(page, 4);
  assert.ok(!before.includes(now[1]), "the new slide comes right after the first");
  // The sample's first slide has that layout; the new one has it too.
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).split('layout = "Title slide"').length === 3, "the new slide saved");
});

test("the strip follows the slide shown", async () => {
  const { page } = await rig.open();
  await count(page, 3);
  for (let slide = 4; slide <= 10; slide += 1) {
    await page.locator("[data-sorter-add]").click();
    await count(page, slide);
  }
  /** Whether the thumbnail of the slide shown is whole in the strip. */
  const inView = () =>
    page.evaluate(() => {
      const [list, item] = [document.querySelector(".sorter ol"), document.querySelector("[data-slide-item].shown")];
      const [all, one] = [list.getBoundingClientRect(), item.getBoundingClientRect()];
      return one.top >= all.top - 1 && one.bottom <= all.bottom + 1;
    });
  await until(inView, "the slide just added in the strip");
  // Back to the first with the keys of the canvas.
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  const all = await slides(page);
  const shown = () => page.locator("[data-slide-item].shown").getAttribute("data-slide-item");
  for (let rank = all.indexOf(await shown()); rank > 0; rank -= 1) {
    await page.keyboard.press("PageUp");
    await until(async () => (await shown()) === all[rank - 1], `slide ${rank}`);
  }
  await until(inView, "the first slide in the strip");
  await page.close();
});

test("a picture is made for its size in the list, in a slide that changes too", async () => {
  const { page, folder } = await rig.open();
  const third = (await count(page, 3))[2];
  // The picture is another now: the page that shows it is sent again at the next change.
  await writeFile(join(folder, "tank.png"), png(1600, 1000));
  const thumbnails = page.locator("[data-slide-item] .thumb img");
  await rightClick(page, third);
  await page.locator("[data-slide-menu] [data-command=duplicateSlide]").click();
  await count(page, 4);
  await until(() => isFitted(thumbnails.nth(3)), "a small picture of the copy");
  await until(() => isFitted(thumbnails.nth(2)), "a small picture in the list");
  await page.close();
});

test("on a dense screen, the canvas has pictures for its size at each zoom, and so has the slide at a click", async () => {
  const steps = 'mask = "rounded"\n\n[[slides.elements.steps]]\nopacity = 0.0\n\n[[slides.elements.steps]]\nat = 1\nopacity = 1.0\n';
  const { page } = await rig.open(
    2,
    (_, folder) => writeFile(join(folder, "tank.png"), png(3000, 1875)),
    (toml) => toml.replace('mask = "rounded"\nradius = 0.1\n', steps),
  );
  await page.locator(`[data-slide-item="${(await count(page, 3))[2]}"]`).click();
  const canvas = page.locator(".sheet[data-slide] > img");
  const fitted = (image) => isFitted(image).catch(() => false);
  await until(() => fitted(canvas), "a picture made for the canvas");
  await page.locator("[data-view-click='1']").click();
  /** Whether the layer with the picture has it for its size: the others have none to read. */
  const layered = async () => {
    for (const image of await page.locator(".sheet [data-layers] img").all()) if (await fitted(image)) return true;
    return false;
  };
  await until(layered, "a picture made for the slide at a click");
  for (let press = 0; press < 3; press += 1) await page.locator("[data-command=zoomIn]").first().click();
  await until(layered, "a larger one once zoomed in");
  await page.locator("[data-view-click=all]").click();
  await until(() => fitted(canvas), "a larger one on the canvas");
  await page.close();
});

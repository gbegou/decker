// decker Stage from end to end, the pictures of slides: a file replaced on the disk shows at once, and each view that
// draws small slides (the slides of another presentation, two versions compared, the layouts) asks for
// pictures of its own size. The proposals of an assistant are in assistants.test.mjs.

import assert from "node:assert/strict";
import { cp, mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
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

/** The picture of the sample, larger than any view of these tests shows it. */
const large = (_, folder) => writeFile(join(folder, "tank.png"), png(3000, 1875));

/** Runs a command from a menu of the menu bar. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Waits until the picture of the sample in a small slide is made for the size of the view. */
async function fitted(image, what) {
  await image.waitFor();
  // A picture that is replaced while it is read is looked at again.
  await until(() => isFitted(image).catch(() => false), `${what} made for its size`);
}

test("a picture replaced on the disk shows at once, on the canvas and in the list", async () => {
  const { page, folder } = await rig.open();
  const items = page.locator("[data-slide-item]");
  await until(async () => (await items.count()) === 3, "three slides");
  await items.nth(2).click();
  /** What the picture of a slide has in its first corner. */
  const color = (image) =>
    image.evaluate(async (img) => {
      const svg = await (await fetch(img.src)).text();
      const held = new Image();
      held.src = /<image[^>]*href="(data:image\/[^"]+)"/.exec(svg)?.[1] ?? "";
      await held.decode();
      const canvas = Object.assign(document.createElement("canvas"), { width: 1, height: 1 });
      const pen = canvas.getContext("2d");
      pen.drawImage(held, 0, 0);
      return pen.getImageData(0, 0, 1, 1).data.join();
    }).catch(() => "");
  const green = "30,160,60,255";
  const [canvas, thumbnail] = [page.locator(".sheet[data-slide] > img"), items.nth(2).locator(".thumb img")];
  await until(async () => ![green, ""].includes(await color(canvas)), "the picture as it was");
  // Another program writes the file: nothing is done in the window.
  await writeFile(join(folder, "tank.png"), png(1600, 1000, [30, 160, 60]));
  await until(async () => (await color(canvas)) === green, "the new picture on the canvas");
  await until(async () => (await color(thumbnail)) === green, "the new picture in the list");
  await page.close();
});

test("the slides of another presentation have pictures for their size", async () => {
  const { page, folder } = await rig.open(1, large);
  const other = join(await mkdtemp(join(tmpdir(), "decker-other-")), "Other");
  await cp(folder, other, { recursive: true });
  page.once("dialog", (dialog) => void dialog.accept(other));
  await menu(page, "Slide", "slidesFrom");
  await fitted(page.locator("[data-pick] img").nth(2), "a picture to pick");
  await page.close();
});

test("two versions compared have pictures for their size", async () => {
  const { page } = await rig.open(1, large);
  await menu(page, "View", "toggleVersions");
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByPlaceholder("Description").fill("First");
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByText("First", { exact: true }).waitFor();
  // A change on the slide with the picture: an ellipse more.
  await page.locator("[data-slide-item]").nth(2).click();
  await until(() => page.locator("[data-slide-item]").nth(2).evaluate((item) => item.classList.contains("shown")), "the third slide");
  await menu(page, "Insert", "insertEllipse");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) !== "Saved", "the change");
  await versions.getByRole("button", { name: "Compare" }).click();
  await fitted(page.locator("[data-side=before] img").first(), "the slide before");
  await fitted(page.locator("[data-side=after] img").first(), "the slide after");
  await page.close();
});

test("the pictures of the layouts are for the size of their tiles", async () => {
  // A layout with the picture of the sample in it, as one with a photo behind its title.
  const element = '\n[[layouts.elements]]\ntype = "picture"\nrect = [57.6, 130.0, 300.0, 220.0]\nsource = "tank.png"\n\n[[layouts]]\nname = "Title slide"\n';
  const { page } = await rig.open(1, large, (toml) => toml.replace('\n[[layouts]]\nname = "Title slide"\n', element));
  await page.locator("[data-slide-panel] [data-field=layout]").press("Enter");
  const tile = page.locator('[data-layout-choices] [data-layout-picture="Title and content"]');
  await tile.waitFor();
  const { pixels, shown } = await pictureIn(tile);
  // 300 points wide of the 960 of a slide. Tiles ask the smallest width there is, 200 pixels for a whole slide.
  const least = Math.floor(shown * (300 / 960));
  assert.ok(pixels >= least && pixels <= Math.ceil(2 * shown * (300 / 960)), `${pixels} pixels for ${least}`);
  await page.close();
});

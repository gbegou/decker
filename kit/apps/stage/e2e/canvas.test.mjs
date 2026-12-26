// decker Stage from end to end, on the canvas: choosing by a rubber band, pictures
// dropped and pasted, Enter into a group, the caption of a picture typed on the slide.
//
// Every test opens a fresh copy of the sample presentation; its third slide has a
// picture with a caption, a table, an ellipse, an arrow, Typst markup and a group.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** The top-level elements of the slide shown, back to front. */
const elements = (page) => page.locator("rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** The elements chosen on the canvas. */
const chosen = (page) => page.locator("rect.frame.chosen").evaluateAll((all) => all.map((one) => one.dataset.element));

/** Saves with the keyboard and waits for the file to be written. */
async function save(page) {
  const saved = page.locator("[data-status=saved]");
  await until(async () => (await saved.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await saved.innerText()) === "Saved", "the presentation to be saved");
}

/** Shows the third slide through the sorter. */
async function showThird(page) {
  const id = (await slides(page))[2];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await elements(page)).length === 7, "the elements of the slide");
}

/** A point of the slide (in points, the slide is 960 wide) on the screen. */
async function onScreen(page, x, y) {
  const sheet = await page.locator(".sheet").boundingBox();
  const scale = sheet.width / 960;
  return { x: sheet.x + x * scale, y: sheet.y + y * scale };
}

/** Drags the mouse from one point of the slide to another, with Shift held or not. */
async function band(page, from, to, shift = false) {
  const [start, end] = [await onScreen(page, ...from), await onScreen(page, ...to)];
  if (shift) await page.keyboard.down("Shift");
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y, { steps: 6 });
  await page.locator("rect[data-band]").waitFor({ state: "attached" });
  await page.mouse.up();
  if (shift) await page.keyboard.up("Shift");
}

/** The block of an element in presentation.toml that has a line, such as `source = "tank.png"`. */
function blockOf(toml, line) {
  const block = toml.split("[[slides.elements]]").find((one) => one.includes(line));
  assert.ok(block, `no element with ${line}`);
  return block;
}

test("a rubber band selects the elements it touches, and with Shift adds more", async () => {
  const { page } = await rig.open();
  await showThird(page);
  const all = await elements(page);
  // From the empty place left of the ellipse to the middle of the arrow.
  await band(page, [380, 300], [650, 340]);
  await until(async () => (await chosen(page)).length === 2, "two elements chosen");
  assert.deepEqual((await chosen(page)).sort(), [all[3], all[4]].sort());
  // With Shift, a band over the table adds it.
  await band(page, [380, 290], [450, 250], true);
  await until(async () => (await chosen(page)).length === 3, "the table added");
  assert.ok((await chosen(page)).includes(all[2]));
  // The band is gone once let go.
  assert.equal(await page.locator("rect[data-band]").count(), 0);
  await page.close();
});

test("a picture dropped on the canvas is copied into the folder and placed where it fell", async () => {
  const { page, file, folder } = await rig.open();
  await showThird(page);
  const bytes = [...(await readFile(join(folder, "tank.png")))];
  const at = await onScreen(page, 600, 450);
  await page.evaluate(
    ({ bytes, at }) => {
      const transfer = new DataTransfer();
      transfer.items.add(new File([new Uint8Array(bytes)], "dropped.png", { type: "image/png" }));
      const area = document.querySelector("[data-canvas]");
      const init = { bubbles: true, cancelable: true, dataTransfer: transfer, clientX: at.x, clientY: at.y };
      area.dispatchEvent(new DragEvent("dragover", init));
      area.dispatchEvent(new DragEvent("drop", init));
    },
    { bytes, at },
  );
  await until(async () => (await elements(page)).length === 8, "the picture on the slide");
  await save(page);
  const block = blockOf(await readFile(file, "utf8"), 'source = "figures/dropped.png"');
  const [x, y, width, height] = /^rect = \[([^\]]*)\]/m.exec(block)[1].split(",").map(Number);
  assert.ok(Math.abs(x + width / 2 - 600) < 1 && Math.abs(y + height / 2 - 450) < 60, `placed where dropped: ${block}`);
  assert.deepEqual(await readFile(join(folder, "figures/dropped.png")), await readFile(join(folder, "tank.png")));
  await page.close();
});

test("a picture pasted from the clipboard is put on the slide", async () => {
  const { page, file, folder } = await rig.open();
  await showThird(page);
  const bytes = [...(await readFile(join(folder, "tank.png")))];
  await page.evaluate(async (bytes) => {
    const blob = new Blob([new Uint8Array(bytes)], { type: "image/png" });
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
  }, bytes);
  const empty = await onScreen(page, 380, 300);
  await page.mouse.click(empty.x, empty.y);
  await page.keyboard.press("Control+v");
  await until(async () => (await elements(page)).length === 8, "the picture on the slide");
  await save(page);
  blockOf(await readFile(file, "utf8"), 'source = "figures/pasted.png"');
  await page.close();
});

test("Enter on a group types in its first element with a text, and on a picture in its caption", async () => {
  const { page, file } = await rig.open();
  await showThird(page);
  const all = await elements(page);
  const ellipse = await page.locator(`rect.frame[data-element="${all[3]}"]`).boundingBox();
  await page.mouse.click(ellipse.x + ellipse.width / 2, ellipse.y + ellipse.height / 4);
  await until(async () => (await chosen(page))[0] === all[3], "the ellipse chosen");
  const before = Number(await page.locator('[data-field="rect.x"]').inputValue());
  // The ellipse ("Crest") and the arrow, chosen by a band and grouped: the group is chosen.
  await band(page, [380, 300], [650, 340]);
  await until(async () => (await chosen(page)).length === 2, "two elements chosen");
  await page.keyboard.press("Control+g");
  await until(async () => (await elements(page)).length === 6, "the group made");
  await until(async () => (await chosen(page)).length === 1, "the group chosen");
  await page.keyboard.press("Enter");
  // Typing goes to the ellipse inside the group, at the end of its text.
  await page.locator(`[data-editing="${all[3]}"]`).waitFor();
  await page.keyboard.type("s");
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[data-editing]").count()) === 0, "the text to be left");
  // Its place is said in points of the page, as before it was grouped, and a new one typed in points.
  const left = page.locator('[data-field="rect.x"]');
  assert.equal(Number(await left.inputValue()), before, "the left side in points");
  await left.fill(String(before + 20));
  await left.press("Enter");
  await until(async () => Number(await left.inputValue()) === before + 20, "the ellipse moved in its group");
  // It is dragged alone too; Escape then goes out to the group, which was there all along.
  const grown = await page.locator("rect.selection").boundingBox();
  await page.mouse.move(grown.x + grown.width / 2, grown.y + grown.height / 2);
  await page.mouse.down();
  await page.mouse.move(grown.x + grown.width / 2, grown.y + grown.height / 2 + 30, { steps: 4 });
  await page.mouse.up();
  await until(async () => (await page.locator("rect.selection").boundingBox())?.y > grown.y + 20, "the ellipse dragged alone");
  assert.equal((await chosen(page)).length, 0, "the group is not what is selected");
  await page.keyboard.press("Escape");
  await until(async () => (await chosen(page)).length === 1, "the group selected again");

  // The picture: Enter puts the caret at the end of its caption, drawn on the slide.
  const picture = await page.locator(`rect.frame[data-element="${all[1]}"]`).boundingBox();
  await page.mouse.click(picture.x + picture.width / 2, picture.y + picture.height / 3);
  await until(async () => (await chosen(page)).includes(all[1]), "the picture chosen");
  await page.keyboard.press("Enter");
  await page.locator(`[data-editing="${all[1]}"]`).waitFor();
  await page.locator("line[data-caret]").waitFor({ state: "attached" });
  await page.keyboard.type(" at noon");
  await page.keyboard.press("Escape");
  await save(page);
  const toml = await readFile(file, "utf8");
  assert.match(toml, /caption = "The wave tank at noon"/);
  assert.match(toml, /text = "Crests"/);
  await page.close();
});

test("bold set at a bare caret makes the letters typed next bold, and set off again plain", async () => {
  const { page, file } = await rig.open();
  // The second slide's title, "The moon *pulls*", typed in by a double click.
  const id = (await slides(page))[1];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await elements(page)).length > 0, "the elements of the slide");
  const title = await page.locator(`rect.frame[data-element="${(await elements(page))[0]}"]`).boundingBox();
  await page.mouse.dblclick(title.x + title.width / 2, title.y + title.height / 2);
  await page.locator("line[data-caret]").waitFor({ state: "attached" });
  await page.keyboard.press("Home");
  const bold = (on) => page.locator(`[data-command="bold"][aria-pressed="${on}"]`).count();
  await until(async () => (await bold(false)) === 1, "bold off at the start");
  await page.keyboard.press("Control+b");
  await until(async () => (await bold(true)) === 1, "bold on at the caret");
  await page.keyboard.type("Look");
  await page.keyboard.press("Control+b");
  await until(async () => (await bold(false)) === 1, "bold off again");
  await page.keyboard.type(": ");
  await page.keyboard.press("Escape");
  await save(page);
  assert.match(await readFile(file, "utf8"), /text = "\*\*Look\*\*: The moon \*pulls\*"\n/);
  await page.close();
});

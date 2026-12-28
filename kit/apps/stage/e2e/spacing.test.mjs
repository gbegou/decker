// decker Stage from end to end: the space around the paragraphs of a slide and between their
// lines, and how a line is dashed. Each is set in the panel, drawn, and saved.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

const TALK = `format = 3
width = 960.0
height = 540.0

[[slides]]

[[slides.elements]]
type = "text"
rect = [80.0, 80.0, 400.0, 300.0]

[[slides.elements.paragraphs]]
text = "The tide rises"

[[slides.elements.paragraphs]]
text = "The tide falls"

[[slides.elements]]
type = "shape"
shape = "Line"
rect = [520.0, 100.0, 300.0, 0.0]
stroke = { color = "#0b3d5c", width = 4.0 }
`;

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Saves, and gives what is written. */
async function saved(page, file, words) {
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).includes(words), `${words} to be saved`);
  return readFile(file, "utf8");
}

/** Clicks the middle of an element of the slide. */
async function select(page, rank) {
  const box = await page.locator("rect.frame[data-element]").nth(rank).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.locator("[data-element-panel]").waitFor();
}

test("paragraphs are set apart, and their lines, in the panel", async () => {
  const { page, file } = await rig.open(1, undefined, () => TALK);
  await select(page, 0);
  const picture = () => page.locator(".sheet img").first().getAttribute("src");
  const before = await picture();
  for (const [name, value] of [
    ["Space before (pt)", "12"],
    ["Space after (pt)", "0"],
    ["Line spacing", "1.5"],
  ]) {
    const field = page.getByLabel(name, { exact: true });
    await field.fill(value);
    await field.press("Enter");
  }
  await until(async () => (await picture()) !== before, "the slide to be drawn again");
  const toml = await saved(page, file, "line_spacing = 1.5");
  assert.equal(toml.match(/space_before = 12\.0/g).length, 2, "both paragraphs of the box");
  assert.equal(toml.match(/space_after = 0\.0/g).length, 2);
  assert.ok(toml.startsWith("format = 5\n"));

  // An empty field is the usual space again.
  const field = page.getByLabel("Space before (pt)", { exact: true });
  await field.fill("");
  await field.press("Enter");
  await page.keyboard.press("Control+s");
  await until(async () => !(await readFile(file, "utf8")).includes("space_before"), "no space of its own");
  await page.close();
});

test("a text box keeps its words on one line when asked", async () => {
  const { page, file } = await rig.open(1, undefined, () => TALK.replace("The tide rises", "The tide rises twice a day on most coasts, and once on a few"));
  await select(page, 0);
  const picture = () => page.locator(".sheet img").first().getAttribute("src");
  const before = await picture();
  const box = page.getByRole("checkbox", { name: "No line wrap" });
  await box.check();
  await until(async () => (await picture()) !== before, "the slide to be drawn again");
  await saved(page, file, "no_wrap = true");
  await box.uncheck();
  await page.keyboard.press("Control+s");
  await until(async () => !(await readFile(file, "utf8")).includes("no_wrap"), "lines that wrap again");
  await page.close();
});

test("a line is dashed in the panel", async () => {
  const { page, file } = await rig.open(1, undefined, () => TALK);
  await select(page, 1);
  await page.getByRole("combobox", { name: "Line style" }).selectOption("Dashed line");
  const toml = await saved(page, file, 'dash = "dashed"');
  assert.ok(toml.includes('width = 4.0'), "the rest of the line stays");
  await page.getByRole("combobox", { name: "Line style" }).selectOption("Solid line");
  await page.keyboard.press("Control+s");
  await until(async () => !(await readFile(file, "utf8")).includes("dash"), "a line in one piece again");
  await page.close();
});

test("going back to a solid line is a change, before the dashed one is answered", async () => {
  const { page, file } = await rig.open(1, undefined, () => TALK);
  await select(page, 1);
  // Both in one go: the session cannot answer between them, however fast the machine is.
  await page.getByRole("combobox", { name: "Line style" }).evaluate((list) => {
    for (const dash of ["dashed", "solid"]) {
      list.value = dash;
      list.dispatchEvent(new Event("change", { bubbles: true }));
    }
  });
  // The width gives the file something to be saved for.
  const width = page.getByLabel("Line width (pt)", { exact: true });
  await width.fill("5");
  await width.press("Enter");
  const toml = await saved(page, file, "width = 5.0");
  assert.ok(!toml.includes("dash"), toml);
  await page.close();
});

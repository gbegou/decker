// decker Stage from end to end: slides brought from another presentation with their pictures,
// layouts kept as a file, given to a presentation and started from, and layouts and themes
// made, named and removed. Every test opens a fresh copy of the sample presentation.

import assert from "node:assert/strict";
import { cp, mkdir, mkdtemp, readFile, readdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Where screenshots go, when asked for (`DECKER_SHOTS=/some/folder`). */
const shots = process.env.DECKER_SHOTS;

/** A picture of the window, when asked for. */
async function shoot(page, name) {
  if (!shots) return;
  await mkdir(shots, { recursive: true });
  await page.screenshot({ path: join(shots, `${name}.png`) });
}

/** Runs a command from a menu of the menu bar. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Answers the boxes that ask for a path, in order (a browser asks with `prompt`). */
function answer(page, ...paths) {
  const next = (dialog) => {
    void dialog.accept(paths.shift());
    if (paths.length > 0) page.once("dialog", next);
  };
  page.once("dialog", next);
}

/** Saves, and gives the text of the presentation once it is written. */
async function saved(page, file) {
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

/** How many slides the strip shows. */
const count = (page) => page.locator("[data-slide-item]").count();

/** An orange picture, 40 by 30: not the one of the sample. */
const ORANGE = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAACgAAAAeCAIAAADRv8uKAAAAK0lEQVR42u3NMQ0AAAgDsIlANjrRgQw4mvRvputExGKxWCwWi8VisVj8N179NySKKrrtjAAAAABJRU5ErkJggg==",
  "base64",
);

/** A second presentation: a copy of the open one, with another font and another picture under the same name. */
async function another(folder) {
  const other = join(await mkdtemp(join(tmpdir(), "decker-other-")), "Autre exposé");
  await cp(folder, other, { recursive: true });
  const file = join(other, "presentation.toml");
  const text = await readFile(file, "utf8");
  await writeFile(file, text.replaceAll('"Ocean"', '"Desert"').replaceAll("#1f4e79", "#8a4b08"));
  const picture = text.match(/source = "([^"]+\.(?:svg|png))"/)[1];
  await writeFile(join(other, picture), ORANGE);
  return { other, picture };
}

test("slides chosen in another presentation come after the one shown, with their pictures and their formatting", async () => {
  const { page, file, folder } = await rig.open();
  const { other, picture } = await another(folder);
  answer(page, other);
  await menu(page, "Slide", "slidesFrom");
  await page.locator("[data-slide-picker]").waitFor();
  await until(async () => (await page.locator("[data-pick] img").count()) === 3, "a picture of each slide");
  // From the keyboard: the first slide is taken, then the last with the arrows; Shift would take the row.
  await page.keyboard.press("Space");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Space");
  assert.equal(await page.locator("[data-pick-bring]").innerText(), "Insert 2 slides");
  await page.locator("[data-pick-all]").click();
  await page.getByLabel("Keep source formatting").check();
  await shoot(page, "reuse-picker");
  await page.locator("[data-pick-bring]").click();
  await until(async () => (await count(page)) === 6, "the slides brought");
  await shoot(page, "reuse-brought");
  const toml = await saved(page, file);
  assert.match(toml, /name = "Desert"/);
  // Our picture is as it was; theirs has a name of its own, which their slide names.
  const copy = "figures/tank.png";
  assert.deepEqual(await readFile(join(folder, copy)), ORANGE);
  assert.ok(toml.includes(`source = "${copy}"`) && toml.includes(`source = "${picture}"`), toml);
  // One step of undo takes them all away.
  await page.locator('[data-command="undo"]').first().click();
  await until(async () => (await count(page)) === 3, "the slides to go");
  await page.close();
});

test("in a small window, the slides to choose from scroll and none covers another", async () => {
  const { page, folder } = await rig.open();
  const { other } = await another(folder);
  await page.setViewportSize({ width: 640, height: 360 });
  answer(page, other);
  await menu(page, "Slide", "slidesFrom");
  await until(async () => (await page.locator("[data-pick] img").count()) === 3, "a picture of each slide");
  const places = await page.locator("[data-pick]").evaluateAll((all) => all.map((one) => one.getBoundingClientRect().toJSON()));
  const [first, second, third] = places;
  assert.ok(third.top >= Math.max(first.bottom, second.bottom), `the third slide starts at ${third.top}, the first ends at ${first.bottom}`);
  await page.close();
});

test("slides brought with this presentation's formatting use its layouts, and Escape brings nothing", async () => {
  const { page, file, folder } = await rig.open();
  const { other } = await another(folder);
  answer(page, other);
  await menu(page, "Slide", "slidesFrom");
  await page.locator("[data-slide-picker]").waitFor();
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[data-slide-picker]").count()) === 0, "the box to close");
  assert.equal(await count(page), 3);
  answer(page, other);
  await menu(page, "Slide", "slidesFrom");
  await page.locator('[data-pick="1"]').click();
  await page.locator("[data-pick-bring]").click();
  await until(async () => (await count(page)) === 4, "the slide brought");
  const toml = await saved(page, file);
  assert.doesNotMatch(toml, /Desert/);
  assert.equal(await page.locator("[data-reuse-carried]").count(), 0, "nothing to say");
  await page.close();
});

test("a slide whose layout isn't in this presentation keeps its own formatting, and the person is told", async () => {
  const { page, file, folder } = await rig.open();
  const { other } = await another(folder);
  const theirs = join(other, "presentation.toml");
  const text = await readFile(theirs, "utf8");
  const [, name] = text.match(/layout = "([^"]+)"/);
  await writeFile(theirs, text.replaceAll(`"${name}"`, '"Results"'));
  answer(page, other);
  await menu(page, "Slide", "slidesFrom");
  await page.locator('[data-pick="0"]').click();
  await page.locator("[data-pick-bring]").click();
  await until(async () => (await count(page)) === 4, "the slide brought");
  const told = page.locator("[data-reuse-carried]");
  await told.getByText("1 slide kept the source formatting, no layout here is named Results").waitFor();
  await shoot(page, "reuse-kept");
  const toml = await saved(page, file);
  assert.match(toml, /name = "Results"[^[]*theme = "Desert"/);
  await page.close();
});

test("layouts are kept as a file, given to another presentation, and a new one starts from them", async () => {
  const { page, folder } = await rig.open();
  const { other } = await another(folder);
  const place = await mkdtemp(join(tmpdir(), "decker-layouts-"));
  const layouts = join(place, "Laboratoire.dkl");
  // Saved from the other presentation, without its ending: it is added.
  answer(page, other);
  await menu(page, "File", "openFolder");
  await until(async () => (await page.title()).includes("Autre exposé"), "the other presentation");
  await page.waitForSelector(".sheet img");
  answer(page, join(place, "Laboratoire"));
  await menu(page, "Slide", "saveLayouts");
  await until(async () => (await readdir(place)).includes("Laboratoire.dkl"), "the file of layouts");

  answer(page, folder);
  await menu(page, "File", "openFolder");
  await until(async () => !(await page.title()).includes("Autre exposé"), "the first presentation again");
  await page.waitForSelector(".sheet img");
  answer(page, layouts);
  await menu(page, "Slide", "applyLayouts");
  await until(async () => (await page.locator('[data-status=saved]').innerText()) === "Not saved", "the layouts applied");
  await menu(page, "Slide", "editLayouts");
  await page.locator('[data-design-item="Theme:Desert"]').waitFor();
  assert.equal(await page.locator('[data-design-item="Theme:Ocean"]').count(), 0);
  await page.close();

  // From the start screen.
  const fresh = await rig.startScreen();
  answer(fresh, layouts, join(place, "Thèse.dks"));
  await fresh.getByRole("button", { name: "New from layouts…" }).click();
  await fresh.waitForSelector(".sheet img");
  assert.equal(await count(fresh), 1);
  await shoot(fresh, "reuse-new");
  await fresh.close();
});

test("a layout is made, named, given a theme and removed", async () => {
  const { page, file } = await rig.open();
  await menu(page, "Slide", "editLayouts");
  await page.locator('.designs [data-command="newTheme"]').click();
  await page.locator('[data-design-item="Theme:New theme"][aria-current="true"]').waitFor();
  await page.locator('.designs [data-command="newLayout"]').click();
  await page.locator('[data-design-item="Layout:New layout"][aria-current="true"]').waitFor();
  const name = page.locator("[data-design-name]");
  await name.fill("Results");
  await name.press("Enter");
  await page.locator('[data-design-item="Layout:Results"][aria-current="true"]').waitFor();
  await page.locator("[data-design-theme]").selectOption("Ocean");
  await page.locator('[data-design-item="Layout:Results"]', { hasText: "Theme: Ocean" }).waitFor();
  await page.waitForSelector('.sheet[data-design="Results"] img');
  // The places of its slides are outlined; one is added, and set from its fields.
  await page.locator('[data-placeholder-outline="title"]').waitFor();
  await page.locator('[data-placeholder-add="subtitle"]').click();
  await page.locator('[data-placeholder="subtitle"] summary').click();
  const top = page.locator('[data-placeholder="subtitle"] [data-field="rect.y"]');
  await top.fill("60");
  await top.press("Enter");
  await until(async () => (await page.locator('[data-placeholder-outline="subtitle"]').getAttribute("y")) === "60", "the place to move");
  // The title says nothing of its own: its fields show what the theme gives. Moved, it can go back.
  const title = page.locator('[data-placeholder="title"]');
  await title.locator("summary").click();
  const height = title.locator('[data-field="rect.y"]');
  const ofTheme = await height.inputValue();
  assert.notEqual(ofTheme, "");
  const back = title.locator("[data-placeholder-theme]");
  await height.fill("100");
  await height.press("Enter");
  await back.click();
  await until(async () => (await height.inputValue()) === ofTheme, "the title to go back to its theme's place");
  await back.waitFor({ state: "detached" });
  await shoot(page, "reuse-design");
  let toml = await saved(page, file);
  assert.match(toml, /name = "Results"\ntheme = "Ocean"/);
  await menu(page, "Slide", "deleteDesign");
  await until(async () => (await page.locator('[data-design-item="Layout:Results"]').count()) === 0, "the layout to go");
  await until(async () => (await page.locator('[data-design-item][aria-current="true"]').count()) === 1, "another to be shown");
  toml = await saved(page, file);
  assert.doesNotMatch(toml, /Results/);
  await page.close();
});

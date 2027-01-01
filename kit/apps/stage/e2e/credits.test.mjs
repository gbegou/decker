// The caption and the credit of a picture in decker Stage: kept with the picture, and shown under
// it, in the corner of the slide or at its foot.

import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { firstSheet, lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the sample with the picture of its third slide selected. */
async function withPicture(prepare) {
  const opened = await rig.open(1, prepare);
  const { page } = opened;
  await page.locator("[data-slide-item]").nth(2).click();
  const frames = page.locator("rect.frame[data-element]");
  await until(async () => (await frames.count()) === 7, "the elements of the slide");
  const box = await frames.nth(1).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 3);
  const panel = page.locator("[data-element-panel] [data-picture-credit]");
  await panel.waitFor();
  return { ...opened, panel };
}

/** Saves until the file says something. */
async function says(page, file, pattern) {
  await until(async () => {
    await page.keyboard.press("Control+s");
    return pattern.test(await readFile(file, "utf8"));
  }, `${pattern} in the file`);
}

test("the credit of a picture is written once and shown where it is asked", async () => {
  const { page, file, panel } = await withPicture();
  assert.equal(await panel.locator("[data-show-caption]").isChecked(), true);
  await panel.locator("[data-picture-field=author]").fill("Ana Le Gall");
  await panel.locator("[data-picture-field=license]").fill("CC BY 4.0");
  await panel.locator("[data-picture-field=license]").press("Tab");
  await says(page, file, /\[\[pictures\]\]\nfile = "tank\.png"\ncredit = "Ana Le Gall"\nlicense = "CC BY 4\.0"/);
  let before = await firstSheet(page.locator("main"));
  await panel.locator("[data-show-credit]").check();
  for (const place of ["Under", "Corner", "Footer"]) {
    await panel.locator("[data-credit-place]").selectOption(place);
    await says(page, file, new RegExp(`^credit = "${place.toLowerCase()}"`, "m"));
    await until(async () => (await firstSheet(page.locator("main"))) !== before, `the slide with its credit: ${place}`);
    before = await firstSheet(page.locator("main"));
  }
  assert.equal(await page.locator("aside.right button.error").count(), 0);
  await page.close();
});

test("a caption taken from the slide is kept with the picture, and comes back", async () => {
  const { page, file, panel } = await withPicture();
  await panel.locator("[data-show-caption]").uncheck();
  await says(page, file, /\[\[pictures\]\]\nfile = "tank\.png"\ncaption = "The wave tank"/);
  assert.equal((await readFile(file, "utf8")).match(/The wave tank/g).length, 1);
  // The panel has it a moment after the file: what is typed before would be replaced by it.
  await until(async () => (await panel.locator("[data-picture-caption]").inputValue()) === "The wave tank", "the caption");
  await panel.locator("[data-picture-caption]").fill("The long tank");
  await panel.locator("[data-picture-caption]").press("Tab");
  await panel.locator("[data-show-caption]").check();
  await says(page, file, /source = "tank\.png"\ncaption = "The long tank"/);
  await page.close();
});

test("what is typed in a field of a picture stays while the answer to the change before arrives", async () => {
  const { page, file, panel } = await withPicture((made) => lateMessages(made, '"type":"SlidesModel"'));
  const kept = async (name, words, box) => {
    // A change of a moment before, whose answer comes late, and comes while the field is typed in.
    if (name === "caption") await panel.locator("[data-show-caption]").uncheck();
    else {
      await panel.locator(`[data-picture-field=${name}]`).fill("Someone");
      await panel.locator(`[data-picture-field=${name}]`).press("Tab");
    }
    const field = panel.locator(name === "caption" ? "[data-picture-caption]" : `[data-picture-field=${name}]`);
    await field.fill(words);
    await page.waitForTimeout(700);
    assert.equal(await field.inputValue(), words, `${name}: what was typed is still there`);
    await field.press("Tab");
    if (box) await panel.locator(box).check();
  };
  await kept("caption", "The long tank", "[data-show-caption]");
  await kept("author", "Ana Le Gall", "[data-show-credit]");
  await kept("license", "CC BY 4.0");
  await kept("link", "https://example.org/tank");
  await says(page, file, /source = "tank\.png"\ncaption = "The long tank"\n(\w+ = .*\n)*credit = "under"/);
  await says(page, file, /caption = "The long tank"\ncredit = "Ana Le Gall"\nlicense = "CC BY 4\.0"\nlink = "https:\/\/example\.org\/tank"/);
  await page.close();
});

test("what is typed in a field just come to replaces the words that arrive before the first key", async () => {
  const { page, file, panel } = await withPicture((made) => lateMessages(made, '"type":"SlidesModel"'));
  await panel.locator("[data-show-caption]").uncheck();
  const field = panel.locator("[data-picture-caption]");
  await field.focus();
  await until(async () => (await field.inputValue()) === "The wave tank", "the words of the slide in the field");
  await page.keyboard.type("The long tank");
  await field.press("Tab");
  await says(page, file, /\[\[pictures\]\]\nfile = "tank\.png"\ncaption = "The long tank"/);
  await page.close();
});

test("a caption is saved while the keyboard is still in its field", async () => {
  const { page, file, panel } = await withPicture();
  const field = panel.locator("[data-picture-caption]");
  await field.fill("The long tank");
  await page.keyboard.press("Control+s");
  await until(async () => /caption = "The long tank"/.test(await readFile(file, "utf8")), "the caption in the file");
  assert.equal(await field.inputValue(), "The long tank");
  await page.close();
});

test("a slide of all the credits is added, and says what to do while there is none", async () => {
  const { page, file, panel } = await withPicture();
  await page.getByRole("menuitem", { name: "Slide", exact: true }).click();
  await page.getByRole("menuitem", { name: "New credits slide" }).click();
  await page.getByText("Your picture credits show here.").waitFor();
  await says(page, file, /type = "credits"/);
  await page.locator("[data-slide-item]").nth(2).click();
  const frames = page.locator("rect.frame[data-element]");
  await until(async () => (await frames.count()) === 7, "the elements of the slide");
  const box = await frames.nth(1).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 3);
  await panel.locator("[data-picture-field=author]").fill("Ana Le Gall");
  await panel.locator("[data-picture-field=author]").press("Tab");
  await says(page, file, /credit = "Ana Le Gall"/);
  await page.locator("[data-slide-item]").nth(3).click();
  await until(async () => (await page.getByText("Your picture credits show here.").count()) === 0, "the list");
  assert.equal(await page.locator("aside.right button.error").count(), 0);
  await page.close();
});

test("a picture is sent to the library with its words, and what the library says otherwise is asked about", async () => {
  const { page, file, panel } = await withPicture();
  const folder = await mkdtemp(join(tmpdir(), "decker-e2e-pictures-"));
  const library = join(folder, "pictures.toml");
  await writeFile(library, "");
  const settings = join(rig.settingsFolder, "settings.toml");
  const before = await readFile(settings, "utf8").catch(() => "");
  await writeFile(settings, `pictures_library = ${JSON.stringify(library)}\n${before}`);

  const send = panel.getByRole("button", { name: "Send to library", exact: true });
  await panel.locator("[data-picture-field=author]").fill("Ana Le Gall");
  // What is still in the field goes along.
  await send.click();
  await panel.getByText("Sent to library").waitFor();
  assert.match(await readFile(library, "utf8"), /file = "tank\.png"\ncaption = "The wave tank"\ncredit = "Ana Le Gall"/);
  await send.click();
  await panel.getByText("Already in library").waitFor();

  // What the library says otherwise is offered, and taken only when the person says so.
  await writeFile(library, (await readFile(library, "utf8")).replace("Ana Le Gall", "Ana Le Gall, Ifremer"));
  await panel.getByText("Your library says: Ana Le Gall, Ifremer").waitFor();
  assert.equal(await panel.locator("[data-picture-field=author]").inputValue(), "Ana Le Gall");
  await panel.getByRole("button", { name: "Use library version" }).click();
  await until(async () => (await panel.locator("[data-picture-field=author]").inputValue()) === "Ana Le Gall, Ifremer", "the credit of the library");
  await panel.getByText("In library", { exact: true }).waitFor();

  // A caption taken from the library is that of the picture on the slide too.
  await writeFile(library, (await readFile(library, "utf8")).replace("The wave tank", "The long wave tank"));
  await panel.getByText("Your library says: The long wave tank").waitFor();
  await panel.getByRole("button", { name: "Use library version" }).click();
  await says(page, file, /source = "tank\.png"\ncaption = "The long wave tank"/);
  await panel.getByText("In library", { exact: true }).waitFor();

  await panel.locator("[data-picture-field=author]").fill("Ben Gallois");
  await send.click();
  await panel.getByText("The library says something else: Credit. Replace it?").waitFor();
  assert.match(await readFile(library, "utf8"), /credit = "Ana Le Gall, Ifremer"/, "nothing yet");
  await panel.getByRole("button", { name: "Replace in library" }).click();
  await panel.getByText("Library updated").waitFor();
  assert.match(await readFile(library, "utf8"), /credit = "Ben Gallois"/);
  await writeFile(settings, before);
  await page.close();
});

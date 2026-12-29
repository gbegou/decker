// A font for formulas of the computer, chosen in the layout: its file is copied into the document's folder. The
// computer has one here: Fira Math under another name, in the fonts of a person made for the test.
//
// Only Linux looks for the fonts of a person under HOME.

import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

const FIRA = new URL("../../../crates/decker-typeset/fonts/fira-math/FiraMath-Regular.otf", import.meta.url);

let rig, home;
before(async () => {
  home = await mkdtemp(join(tmpdir(), "decker-e2e-home-"));
  const fonts = join(home, ".local/share/fonts");
  await mkdir(fonts, { recursive: true });
  // The name is there with one byte for each letter, and with two.
  let data = (await readFile(FIRA)).toString("latin1");
  for (const wide of [(word) => word, (word) => word.replace(/./g, "\0$&")]) data = data.replaceAll(wide("Fira"), wide("Tide"));
  await writeFile(join(fonts, "Tide.otf"), Buffer.from(data, "latin1"));
  rig = await start({ env: { HOME: home, XDG_DATA_HOME: join(home, ".local/share") } });
});
after(async () => {
  await rig.stop();
  await rm(home, { recursive: true, force: true });
});

const TEXT = '+++\n[layout]\nbase = "US Letter article"\n+++\n\n# Method\n\n$x$ is a number.\n';

/** Opens a document with its layout shown, once the fonts of the computer are offered. Gives the field of the math font too. */
async function opened(prepare) {
  const { page, file, folder } = await rig.open(TEXT, {}, { prepare });
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  const math = panel.locator('[data-field="text.math_font"]');
  const offered = () => math.evaluate((field) => [...field.list.options].map((one) => [one.value, one.label]));
  await until(async () => (await offered()).some(([name]) => name === "Tide Math"), "the font of the computer to be offered");
  return { page, file, folder, panel, math, offered };
}

test("a math font of the computer is copied into the document, saved at once, and then one of its own", { skip: process.platform !== "linux" }, async () => {
  const { page, file, folder, panel, math, offered } = await opened(slowly);
  const names = await offered();
  assert.deepEqual(names.slice(0, 2).map(([name]) => name), ["Fira Math", "New Computer Modern Math"]);
  assert.deepEqual(names.find(([name]) => name === "Tide Math"), ["Tide Math", "On this computer"]);
  await math.fill("Tide Math");
  // Saved with the keyboard still in the field: the font is in what is saved.
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).includes('math_font = "Tide Math"'), "the font in the file");
  assert.deepEqual(await readdir(join(folder, "fonts")), ["Tide.otf"]);
  assert.match(await panel.locator("[data-copied-font]").innerText(), /Copied into the document's fonts folder/);
  await until(async () => (await offered()).some(([name, label]) => name === "Tide Math" && label === "In the fonts folder"), "a font of the folder");
  await menu(page, "Edit", "undo");
  await until(async () => (await math.inputValue()) === "", "the choice to be taken back");
  await page.close();
});

test("a math font that cannot be copied is not chosen, and the reason is said", { skip: process.platform !== "linux" }, async () => {
  const { page, folder, math } = await opened();
  await writeFile(join(folder, "fonts"), "");
  await math.fill("Tide Math");
  await math.press("Tab");
  await page.getByText("Could not copy Tide Math into the document").first().waitFor();
  // The field shows again what there is with the next answer of the session.
  await until(async () => (await math.inputValue()) === "", "the choice to be as it was");
  await page.close();
});

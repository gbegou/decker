// decker Write in another language than English.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { languageTests } from "../../ui/e2e/language.mjs";
import { start, until } from "./harness.mjs";
import { TEXT, menu, status } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

languageTests({ rig: () => rig, open: async (prepare) => (await rig.open(TEXT, {}, { prepare })).page });

/** The Python of this computer: a macro would ask which one first. */
const python = execFileSync(process.platform === "win32" ? "python" : "python3", ["-c", "import sys; print(sys.executable)"], { encoding: "utf8" }).trim();

test("a macro of an extension asks and answers in French", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), `language = "fr"\npython = ${JSON.stringify(python)}\n`);
  const { page } = await rig.open('1.  How deep?\n\n    ::: {.answer lines="3" points="2"}\n    :::\n');
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  await page.locator('[data-submenu="Examens"]').click();
  await page.locator('[data-menu-entry="Grille de notation"]').click();
  const form = page.locator("[data-macro-asks]");
  await form.getByText("La copie dont elle a les questions et les points.").waitFor();
  await form.getByLabel("Pour").waitFor();
  await form.getByRole("button", { name: "Continuer" }).click();
  await page.locator(".macros").getByText("Sans solution : 1").waitFor();
  await page.close();
});

test("a new document is in the language of the interface, whatever that of the system", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), 'language = "fr"\n');
  const { page } = await rig.open(TEXT);
  await page.goto(page.url().replace(/&open=[^&]*/, ""));
  const fresh = join(await mkdtemp(join(tmpdir(), "decker-new-")), "eau");
  page.once("dialog", (dialog) => dialog.accept(fresh));
  await page.getByRole("button", { name: "Nouveau document…" }).click();
  await page.waitForSelector(".sheet img");
  const made = execFileSync("unzip", ["-p", `${fresh}.dkw`, "document.md"], { encoding: "utf8" });
  assert.match(made, /language = "fr/);
  await page.close();
});

test("a French interface writes English in an English document, and the reverse", async () => {
  for (const [person, own, term] of [["fr", "en-GB", "term"], ["en", "fr", "terme"]]) {
    await writeFile(join(rig.settingsFolder, "settings.toml"), `language = "${person}"\n`);
    const { page, file } = await rig.open(`+++\nlanguage = "${own}"\n+++\n\nWords.\n`);
    await page.locator(".sheet img").first().waitFor();
    await page.keyboard.press("Control+End");
    await menu(page, person === "fr" ? "Insertion" : "Insert", "insertIndexEntry");
    await until(async () => ["Not saved", "Non enregistré"].includes(await status(page, "saved")), "the change to be shown");
    await page.keyboard.press("Control+s");
    await until(async () => new RegExp(`\\b${term}\\b`).test(await readFile(file, "utf8")), term);
    await page.close();
  }
});

test("a box in the pages changes with the language of the window", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), 'language = "en"\n');
  const { page } = await rig.open("Words.\n\n$$ a = val.D9 $$\n");
  const picture = page.locator(".sheet img").first();
  await picture.waitFor();
  // `null` when the picture is replaced while it is read: its address is then of nothing, and one looks again.
  const words = () => picture.evaluate((image) => fetch(image.src).then((found) => found.text(), () => null));
  let english = null;
  await until(async () => (english = await words()) !== null, "the box in English");
  await page.keyboard.press("Control+Comma");
  await page.getByLabel(/^Interface language/).selectOption("fr");
  await until(async () => ![null, english].includes(await words()), "the box in French");
  await page.close();
});

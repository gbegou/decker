// decker Write in another language than English.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { languageTests } from "../../ui/e2e/language.mjs";
import { start } from "./harness.mjs";
import { TEXT } from "./steps.mjs";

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

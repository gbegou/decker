// The captions and the references in decker Write: their options kind by kind in "Document and layout", with examples
// in the language of the document, the form of one reference, and the language that new documents start in.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu, savedMatching, unfold } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig.stop());

const TEXT = `+++
language = "fr"
+++

# Cuve {#sec:cuve}

Voir @eq:a ici.

$$ a = b $$ {#eq:a}

$$ c = d $$ {#eq:c}

| A |
|---|
| 1 |

: Mesures. {#tbl:a}
`;

const plain = async (place) => (await place.innerText()).replace(/\u00a0/g, " ");

test("the options of captions are set for all kinds or for one, with an example in the language of the document", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  await unfold(page, "Captions", "Cross-references");
  const examples = page.locator("[data-examples=captions]");
  await until(async () => (await plain(examples)).includes("Figure 1 – La cuve"), "a French caption");
  assert.match(await plain(page.locator("[data-examples=references]")), /figure 1\s*figures 1 à 3/);

  await page.locator('[data-field="captions.separator"]').selectOption({ label: "Colon (:)" });
  await until(async () => (await plain(examples)).includes("Figure 1 : La cuve"), "a colon");
  await page.locator("[data-field=captions-kind]").selectOption({ label: "Table" });
  await until(async () => (await plain(examples)).trim() === "Tableau 1 : La cuve", "the example of a table only");
  // What the kind says goes before what the document says; a label without a position has no such field.
  await page.locator('[data-field="captions.kinds.table.label"]').selectOption({ label: "Short word and number" });
  await until(async () => (await plain(examples)).trim() === "Tab. 1 : La cuve", "the short word");
  await page.locator('[data-field="captions.kinds.table.size"]').fill("0.9");
  await page.locator('[data-field="captions.kinds.table.size"]').press("Enter");
  await savedMatching(page, file, /\[layout\.captions\]\nseparator = "colon"\n\n\[layout\.captions\.kinds\.table\]\nlabel = "short"\nsize = 0\.9\n/);
  assert.ok(await page.locator("[data-field=captions-kind] option", { hasText: "Table (own options)" }).count());
  if (process.env.DECKER_SHOTS) await page.screenshot({ path: join(process.env.DECKER_SHOTS, "captions.png") });

  await page.locator("[data-field=references-kind]").selectOption({ label: "Equation" });
  assert.equal(await page.locator('[data-field="captions.kinds.equation.position"]').count(), 0);
  await page.locator('[data-field="references.kinds.equation.form"]').selectOption({ label: "Number in parentheses" });
  await until(async () => /^\(1\)\s*\(1\) à \(3\)$/.test((await plain(page.locator("[data-examples=references]"))).trim()), "the number of an equation");
  await page.close();
});

test("one reference has a form of its own, shown as it prints there, and can name several things", async () => {
  const { page, file } = await rig.open(TEXT);
  await page.getByRole("button", { name: /Cuve$/ }).click();
  await page.keyboard.press("End");
  for (let press = 0; press < 6; press++) await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  const form = page.locator("[data-field=reference-form]");
  if ((await form.count()) === 0) await page.keyboard.press("F4");
  await until(async () => (await form.locator("option").count()) > 3, "the examples");
  const options = (await form.locator("option").allInnerTexts()).map((words) => words.replace(/\u00a0/g, " ").trim());
  assert.deepEqual(options, ["équation (1) (layout)", "équation (1)", "éq. (1)", "1", "(1)", "1 (page)", "équation (1) à la page 1"]);
  if (process.env.DECKER_SHOTS) await page.screenshot({ path: join(process.env.DECKER_SHOTS, "reference.png") });
  const labels = page.getByLabel("Refers to");
  await labels.fill("eq:a, eq:c");
  await labels.press("Enter");
  await until(async () => (await form.locator("option").allInnerTexts()).some((words) => words.startsWith("équations")), "the examples for two");
  await form.selectOption("Parens");
  await savedMatching(page, file, /Voir \[@eq:a; @eq:c\]\{\.parens\} ici/);
  await page.close();
});

test("the panel of a code listing has the caption and the label before the code", async () => {
  // The code is long: with a second panel open, what is under it is out of sight.
  const { page } = await rig.open("# Sea\n\n```python\nprint(1)\n```\n\n: The tide {#lst:tide}\n\nAfter.\n");
  await page.getByRole("button", { name: /Sea$/ }).click();
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("F4");
  const panel = page.locator("[data-pane=inspector]");
  await panel.locator("textarea.code").waitFor();
  const names = await panel.locator("label > span:first-child").allInnerTexts();
  assert.deepEqual(names, ["Language", "Caption", "Label", "Code"]);
  await page.close();
});

test("the panel of a cross-reference that was closed stays closed when the layout changes", async () => {
  const { page } = await rig.open(TEXT);
  await page.getByRole("button", { name: /Cuve$/ }).click();
  await page.keyboard.press("End");
  for (let press = 0; press < 6; press++) await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  const panel = page.locator("[data-pane=inspector]");
  await page.locator("[data-field=reference-form]").waitFor();
  await panel.locator("[data-close-panel]").click();
  await panel.waitFor({ state: "detached" });
  await menu(page, "View", "toggleDocument");
  const title = page.getByLabel("Title", { exact: true });
  for (const words of ["One", "Two"]) {
    await title.fill(words);
    await title.press("Enter");
    await until(async () => (await page.locator("[data-status=saved]").innerText()).includes("Not saved"), "the change");
    await new Promise((resolve) => setTimeout(resolve, 600));
    assert.equal(await panel.count(), 0);
  }
  await page.close();
});

test("new documents start in the language chosen for them, whatever that of the interface", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), 'language = "fr"\n');
  const { page } = await rig.open(TEXT);
  await page.keyboard.press("Control+Comma");
  const choice = page.getByLabel("Langue des nouveaux documents");
  assert.equal(await choice.locator("option:checked").innerText(), "Langue de l’interface");
  await choice.selectOption("en-GB");
  if (process.env.DECKER_SHOTS) await page.screenshot({ path: join(process.env.DECKER_SHOTS, "settings.png") });
  await page.keyboard.press("Escape");
  await page.goto(page.url().replace(/&open=[^&]*/, ""));
  const fresh = join(await mkdtemp(join(tmpdir(), "decker-new-")), "water");
  page.once("dialog", (dialog) => dialog.accept(fresh));
  await page.getByRole("button", { name: "Nouveau document…" }).click();
  await page.waitForSelector(".sheet img");
  assert.match(execFileSync("unzip", ["-p", `${fresh}.dkw`, "document.md"], { encoding: "utf8" }), /language = "en-GB"/);
  await page.close();
  await writeFile(join(rig.settingsFolder, "settings.toml"), "");
});

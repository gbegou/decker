// The editions of a document in decker Write: the tags of a block (Only in), the list in the panel of the
// document, the view that dims what one leaves out, and the question before an export to another format.

import assert from "node:assert/strict";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = `+++
[editions.client]
name = "For the client"

[editions.internal]
name = "Internal"
shows = ["internal"]
+++

# Works

For all.

::: {only="internal"}
The cost.
:::
`;

/** Puts the caret at the end of the first paragraph after the heading "Works". */
async function caretInParagraph(page) {
  await page.getByRole("button", { name: "Works", exact: true }).click();
  await page.keyboard.press("ArrowDown");
}

test("Only in gives the selected blocks their tags, and an empty field takes them away", async () => {
  const { page, file } = await rig.open("# Works\n\nOne.\n\nTwo.\n\nThree.\n");
  await caretInParagraph(page);
  await page.keyboard.press("Shift+ArrowDown");
  await menu(page, "Format", "onlyIn");
  const field = page.locator("[data-field=only]");
  await until(async () => field.evaluate((one) => one === document.activeElement), "the keyboard in the field");
  await page.keyboard.type("teacher, internal");
  await page.keyboard.press("Control+s");
  const written = () => readFile(file, "utf8");
  await until(async () => /::: \{only="teacher internal"\}\nOne\.\n\nTwo\.\n:::\n\nThree\./.test(await written()), "the tags in the file");
  await field.fill("");
  await page.keyboard.press("Control+s");
  await until(async () => !/only=/.test(await written()), "no tags in the file");
  await page.close();
});

test("an edition added in the panel is in the file under its name", async () => {
  const { page, file } = await rig.open("One.\n");
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await panel.getByRole("button", { name: "Add edition" }).click();
  await until(async () => panel.locator("[data-edition-name]").evaluate((one) => one === document.activeElement), "the keyboard in the name");
  await page.keyboard.type("Teacher copy");
  await page.keyboard.press("Tab");
  await page.keyboard.type("teacher solution");
  await panel.getByRole("button", { name: "Add edition" }).click();
  await until(async () => (await panel.locator("[data-edition-name]").count()) === 2, "the second one");
  await panel.getByRole("button", { name: "Make default" }).click();
  await page.keyboard.press("Control+s");
  const written = () => readFile(file, "utf8");
  await until(async () => /\[editions\.teacher-copy\]\nname = "Teacher copy"\nshows = \["teacher", "solution"\]/.test(await written()), "the edition in the file");
  assert.match(await written(), /\[editions\.edition\][^]*\[editions\.teacher-copy\]/, "the second is first now");
  await page.close();
});

test("View, Edition dims what an edition leaves out, until all is shown again", async () => {
  const { page } = await rig.open(TEXT);
  const dimmed = page.locator("[data-left-out] > div");
  await menu(page, "View", "viewEdition");
  await page.getByRole("menu", { name: "Edition" }).getByText("For the client").click();
  await until(async () => (await dimmed.count()) === 1, "the cost dimmed");
  await menu(page, "View", "viewEdition");
  await page.getByRole("menu", { name: "Edition" }).getByText("Internal", { exact: true }).click();
  await until(async () => (await dimmed.count()) === 0, "nothing dimmed");
  await page.close();
});

test("an export to LaTeX asks which edition, and the file has nothing of the others", async () => {
  const { page } = await rig.open(TEXT);
  const exported = async (edition) => {
    const target = join(await mkdtemp(join(tmpdir(), "decker-tex-")), "out");
    await menu(page, "File", "exportLatex");
    const box = page.locator("[data-edition-box]");
    if (edition) await box.getByLabel("Edition").selectOption(edition);
    else assert.equal(await box.getByLabel("Edition").inputValue(), "client");
    page.once("dialog", (dialog) => dialog.accept(target));
    await box.getByRole("button", { name: "Export…" }).click();
    await page.locator(".question", { hasText: target }).getByRole("button", { name: "Close" }).click();
    return readFile(join(target, "main.tex"), "utf8");
  };
  assert.doesNotMatch(await exported(), /The cost|internal/);
  assert.match(await exported("Internal"), /The cost/);
  // Escape exports nothing.
  await menu(page, "File", "exportLatex");
  await page.locator("[data-edition-box]").waitFor();
  await page.keyboard.press("Escape");
  await page.locator("[data-edition-box]").waitFor({ state: "detached" });
  await page.close();
});

// The editions of a document in decker Write: the tags of a block (Show in), the list in the panel of the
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

test("Show in gives the selected blocks their tags, and an empty field takes them away", async () => {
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

test("Make default is a button like the others, and moves an edition to the top", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  const look = (name) =>
    page.getByRole("button", { name, exact: true }).evaluate((button) => {
      const { borderTopWidth, borderTopColor, backgroundColor, fontSize } = getComputedStyle(button);
      return { borderTopWidth, borderTopColor, backgroundColor, fontSize };
    });
  await page.getByRole("button", { name: "Make default", exact: true }).waitFor();
  assert.deepEqual(await look("Make default"), await look("Add edition"));
  await page.getByRole("button", { name: "Make default", exact: true }).click();
  await page.keyboard.press("Control+s");
  await until(async () => /editions\.internal\][^]*editions\.client\]/.test(await readFile(file, "utf8")), "the other edition first");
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

test("a copy and the exported sources leave out what the edition seen dims", async () => {
  const { page } = await rig.open(TEXT);
  await menu(page, "View", "toggleSource");
  const pane = page.locator("[data-pane=source]");
  const said = pane.locator("[data-source-edition]");
  await until(async () => (await said.innerText()) === "Whole file, every edition", "the file has everything");
  await pane.getByRole("button", { name: "Typst", exact: true }).click();
  const text = pane.locator(".cm-content");
  await until(async () => (await said.innerText()) === "Edition: Everything" && /The cost/.test(await text.innerText()), "everything in the Typst source");
  await menu(page, "View", "viewEdition");
  await page.getByRole("menu", { name: "Edition" }).getByText("For the client").click();
  await until(async () => (await said.innerText()) === "Edition: For the client" && !/The cost/.test(await text.innerText()), "the source without the cost");
  assert.match(await text.innerText(), /For all/);

  await caretInParagraph(page);
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Control+c");
  await page.getByText("Copied without 1 part that this edition leaves out").waitFor();
  await page.close();
});

test("a tag has a letter, and another name everywhere at once", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  const tag = page.locator("[data-tag=internal]");
  await tag.getByLabel("Letter").fill("N");
  await tag.getByLabel("Letter").press("Enter");
  const name = tag.getByLabel("Tag");
  await name.fill("team");
  await name.press("Enter");
  await page.locator("[data-tag=team]").getByLabel("Number with the rest").check();
  await page.keyboard.press("Control+s");
  const written = () => readFile(file, "utf8");
  await until(async () => /shows = \["team"\][^]*\[tags\.team\]\nletter = "N"\napart = false[^]*\{only="team"\}/.test(await written()), "the new name in the file");
  assert.doesNotMatch(await written(), /tags\.internal|"internal"/);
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

test("an answer space goes in the question, and the panel sets its form and points", async () => {
  const { page, file } = await rig.open("# Exam\n\n1. Why?\n2. How?\n");
  await page.getByRole("button", { name: "Exam", exact: true }).click();
  await page.keyboard.press("ArrowDown");
  await menu(page, "Insert", "insertAnswer");
  const form = page.locator("[data-field=answer-form]");
  await form.selectOption("Squares");
  await page.locator("[data-field=answer-size]").fill("4,5");
  await page.locator("[data-field=answer-points]").fill("2");
  await page.locator("[data-field=answer-points]").press("Enter");
  await page.keyboard.press("Control+s");
  const written = () => readFile(file, "utf8");
  await until(async () => /1\. Why\?\n\n    ::: \{\.answer squares="4\.5cm" points="2"\}\n    :::\n\n2\. How\?/.test(await written()), "the space in the file");
  await page.close();
});

test("the export offers the questions and the answer booklet, without an edition of one's own", async () => {
  const { page } = await rig.open('# Exam\n\n1. Why?\n\n    ::: {.answer points="2"}\n    :::\n');
  // The view dims the question in the booklet, and the space in the questions.
  const dimmed = page.locator("[data-left-out] > div");
  await menu(page, "View", "viewEdition");
  await page.getByRole("menu", { name: "Edition" }).getByText("Answer booklet").click();
  await until(async () => (await dimmed.count()) === 1, "the question dimmed");
  const target = join(await mkdtemp(join(tmpdir(), "decker-tex-")), "out");
  await menu(page, "File", "exportLatex");
  const box = page.locator("[data-edition-box]");
  await box.waitFor();
  assert.deepEqual(await box.locator("option").evaluateAll((all) => all.map((one) => one.value)), ["", "questions", "booklet", "all"]);
  await box.getByLabel("Edition").selectOption("Answer booklet");
  await box.getByText("Prints the answer spaces alone").waitFor();
  page.once("dialog", (dialog) => dialog.accept(target));
  await box.getByRole("button", { name: "Export…" }).click();
  await page.locator(".question", { hasText: target }).getByRole("button", { name: "Close" }).click();
  const tex = await readFile(join(target, "main.tex"), "utf8");
  assert.match(tex, /answerlines\{/);
  assert.doesNotMatch(tex, /Why/);
  await page.close();
});

test("an edition of one's own is made the answer booklet in the panel", async () => {
  const { page, file } = await rig.open('+++\n[editions.answers]\nname = "Answers"\n+++\n\nWhy?\n\n::: {.answer}\n:::\n');
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await panel.locator("[data-edition-answers]").selectOption("booklet");
  await panel.getByLabel("Question text").check();
  await page.keyboard.press("Control+s");
  await until(async () => /answers = "booklet"\nquestion_text = true/.test(await readFile(file, "utf8")), "the choice in the file");
  await page.close();
});

test("two paragraphs of other editions are not joined, and the window says why", async () => {
  const { page, file } = await rig.open("# Works\n\nAll.\n\n::: {only=\"internal\"}\nCost.\n:::\n");
  await page.getByRole("button", { name: "Works", exact: true }).click();
  for (const key of ["ArrowDown", "ArrowDown", "Home", "Backspace"]) await page.keyboard.press(key);
  await page.getByText("These two paragraphs are not in the same editions.").first().waitFor();
  assert.match(await readFile(file, "utf8"), /All\.\n\n::: \{only="internal"\}\nCost\./);
  await page.close();
});

// An exam in decker Write: made with its first question, questions picked from a bank, and a variant with its own
// numbers.

import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

/** Keeps a picture of the window when they are asked for. */
const shoot = async (page, name) => {
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, `${name}.png`) });
};

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const BANK = `# Pipes

::: {.exercise only="easy"}
Water flows at $val.U$ in a pipe of $val.depth$. How much?

::: {.answer lines="4" points="2"}
:::

::: {.solution}
$$ Q = val.Q $$
:::
:::

::: {.exercise only="hard"}
What power does the pump need?
:::
`;
const VALUES = `[values.U]
value = 2
[values.depth]
value = 0.5
unit = "m"
[values.Q]
compute = "depth * U"
`;

test("a new exam takes questions from a bank and gets a variant whose answers follow", async () => {
  const place = await mkdtemp(join(tmpdir(), "decker-exam-"));
  for (const [name, text] of [["bank", BANK], ["other", "1. Why?\n"]]) {
    await mkdir(join(place, name));
    await writeFile(join(place, name, "document.md"), text);
  }
  await writeFile(join(place, "bank", "values.toml"), VALUES);
  const { page } = await rig.open("One.\n");
  const exam = join(place, "midterm");
  page.once("dialog", (dialog) => dialog.accept(exam));
  await menu(page, "File", "newExam");
  await until(async () => (await page.title()).includes("midterm"), "the exam to be open");

  page.once("dialog", (dialog) => dialog.accept(join(place, "bank")));
  await menu(page, "Insert", "insertQuestions");
  const box = page.locator("[data-bank]");
  await box.locator("[data-question]").first().waitFor();
  await shoot(page, "bank-picker");
  await box.getByLabel("Document").selectOption("other");
  await box.getByText("Why?").waitFor();
  await box.getByLabel("Document").selectOption("bank");
  await box.getByLabel("Search questions…").fill("easy");
  await box.getByText("What power").waitFor({ state: "detached" });
  await box.locator("[data-question='0'] input").check();
  await box.getByText("1 question, 2 points").waitFor();
  await box.locator("[data-bank-bring]").click();
  // The exam has a `depth` of its own.
  await page.locator("[data-bank-brought]").getByText("depth → depthb").waitFor();
  await menu(page, "View", "toggleNotations");
  const values = page.getByRole("region", { name: "Values" });
  await values.getByRole("button", { name: "New variant" }).click();
  await until(async () => (await values.getByRole("combobox").inputValue()) === "values-B.toml", "the values of the variant");
  await values.getByRole("article", { name: "depthb" }).getByRole("button", { name: "Edit" }).click();
  await values.getByLabel("Value", { exact: true }).fill("3");
  await values.getByRole("button", { name: "Save" }).click();
  await values.getByRole("article", { name: "depthb" }).getByRole("button", { name: "Use main value" }).waitFor();
  await shoot(page, "values-variant");
  const target = join(place, "tex");
  await menu(page, "File", "exportLatex");
  const editions = page.locator("[data-edition-box]");
  await editions.waitFor();
  await editions.getByLabel("Edition").selectOption("Answer key B");
  page.once("dialog", (dialog) => dialog.accept(target));
  await editions.getByRole("button", { name: "Export…" }).click();
  await page.locator(".question", { hasText: target }).getByRole("button", { name: "Close" }).click();
  const tex = await readFile(join(target, "main.tex"), "utf8");
  // The number of the variant, the answer computed from it, and its letter.
  for (const piece of ["Water flows", "6.00", "variant"]) assert.ok(tex.includes(piece), piece);
  assert.doesNotMatch(tex, /val\.|depthb/);
  await page.close();
});

test("the points are added up in the text and in the panel, and Problems says what disagrees", async () => {
  const text = `+++
[editions.paper]
name = "Paper"

[editions.key]
name = "Answer key"
shows = ["solution", "bonus"]
+++

Out of

1.  Why?

    ::: {.answer points="2"}
    :::

    ::: {.answer points="1" only="bonus"}
    :::

::: {.exercise only="bonus"}
How?

::: {.answer points="1.5"}
:::
:::
`;
  const { page, file } = await rig.open(text);
  await page.locator("[data-page]").first().waitFor();
  await page.keyboard.press("Control+Home");
  await page.keyboard.press("End");
  await menu(page, "Insert", "insertPoints");
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).includes("$val.points$"), "the total in the file");
  // In an exercise, its own total: in the panel, and where it is asked for.
  await menu(page, "View", "toggleInspector");
  await page.keyboard.press("ArrowDown");
  await page.locator("[data-exercise-points]").getByText("This exercise: 2 points").waitFor();
  await page.keyboard.press("End");
  await menu(page, "Insert", "insertExercisePoints");
  await page.keyboard.press("Control+s");
  await until(async () => (await readFile(file, "utf8")).includes("Why?$val.exercisePoints$"), "the total of the exercise in the file");
  // It is that of the edition viewed.
  await menu(page, "View", "viewEdition");
  await page.getByRole("menu", { name: "Edition" }).getByText("Answer key").click();
  await page.locator("[data-exercise-points]").getByText("This exercise: 3 points").waitFor();
  await menu(page, "View", "toggleDocument");
  const totals = page.locator("[data-edition-points]");
  await totals.nth(1).waitFor();
  assert.deepEqual(await totals.allInnerTexts(), ["Total: 2 points", "Total: 4.5 points"]);
  // Each edition says in a sentence what it prints.
  await page.locator("[data-edition-hint]").getByText("Shows the blocks tagged solution, bonus, and leaves out the other tags.").waitFor();
  await shoot(page, "points-total");
  await menu(page, "View", "toggleProblems");
  await page.getByText("This question is in Answer key, but not in Paper.").waitFor();
  await page.close();
});

test("a value is computed from the others, and a mistake is said", async () => {
  const { page, folder } = await rig.open("$val.A$\n");
  await menu(page, "View", "toggleNotations");
  const values = page.getByRole("region", { name: "Values" });
  const add = async (name, amount) => {
    await values.getByRole("button", { name: "New value" }).click();
    await values.getByLabel("Name", { exact: true }).fill(name);
    await values.getByLabel("Value", { exact: true }).fill(amount);
    await values.getByRole("button", { name: "Save" }).click();
  };
  await add("D", "2");
  await values.getByRole("article", { name: "D" }).waitFor();
  await add("A", "= x^2");
  await values.getByText("Could not compute A: no value is named x.").waitFor();
  await values.getByLabel("Value", { exact: true }).fill("= D^2");
  await values.getByRole("button", { name: "Save" }).click();
  await values.getByRole("article", { name: "A" }).getByText("= D^2").waitFor();
  assert.match(await readFile(join(folder, "values.toml"), "utf8"), /\[values\.A\]\ncompute = "D\^2"/);
  await page.close();
});

test("an answer space is selected with the arrows, a solution has a panel of its own, and the PDF says what is left out", async () => {
  const lines = Array.from({ length: 60 }, (_, at) => `Line ${at + 1} of the paper.`).join("\n\n");
  const text = `+++\ntitle = "Midterm"\n+++\n\n1.  Why?\n\n    ::: {.answer lines="4" points="2"}\n    :::\n\n${lines}\n`;
  const { page, file } = await rig.open(text);
  const sheet = page.locator("[data-page='0']");
  await sheet.waitFor();
  await page.keyboard.press("Control+Home");
  await page.keyboard.press("ArrowDown");
  const points = page.getByLabel("Points");
  await points.waitFor();
  assert.equal(await points.inputValue(), "2");
  // Solution, chosen in the question, goes under it.
  await page.keyboard.press("Control+Home");
  await page.getByRole("combobox", { name: "Paragraph style" }).selectOption({ label: "Solution" });
  await page.keyboard.type("So.");
  await page.locator("[data-pane='inspector'] h2", { hasText: "Solution" }).waitFor();
  await page.keyboard.press("Control+s");
  await until(async () => /1\.\s+Why\?\n\n[^]*\.answer[^]*\.solution\}\n\s+So\./.test(await readFile(file, "utf8")), "the solution under the question");
  // The title is clicked while the caret is far below: the page stays at the title.
  await page.keyboard.press("Control+End");
  const area = page.locator(".area").first();
  await until(async () => (await area.evaluate((node) => node.scrollTop)) > 200, "the end to be shown");
  await area.evaluate((node) => (node.scrollTop = 0));
  const top = await sheet.boundingBox();
  await page.mouse.click(top.x + top.width / 2, top.y + top.height * 0.1);
  await page.locator("[data-pane='whole']").waitFor();
  await page.waitForTimeout(500);
  assert.ok((await area.evaluate((node) => node.scrollTop)) < 100, "the title is still in sight");
  // The PDF leaves the solution out, and says so.
  const target = join(await mkdtemp(join(tmpdir(), "decker-pdf-")), "paper.pdf");
  await menu(page, "File", "exportPdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await page.locator("[data-pdf-dialog]").getByRole("button", { name: "Export…" }).click();
  await page.getByText("One solution was left out.").waitFor();
  await page.close();
});

test("every edition of an exam is exported at once, under one name asked once", async () => {
  const { page } = await rig.open("1.  Why?\n\n    ::: {.answer lines=\"2\" points=\"1\"}\n    :::\n\n    ::: {.solution}\n    So.\n    :::\n");
  const folder = await mkdtemp(join(tmpdir(), "decker-copies-"));
  await writeFile(join(folder, "exam - Questions.pdf"), "Mine.");
  const box = page.locator("[data-pdf-dialog]");
  const ask = async () => {
    await menu(page, "File", "exportPdf");
    await box.locator(".body:not([inert])").waitFor();
    await box.locator('[data-field="edition"]').selectOption({ label: "All editions" });
  };
  await ask();
  const ticks = box.getByRole("group", { name: "Editions to export" });
  assert.deepEqual(await ticks.getByRole("checkbox").evaluateAll((all) => all.map((one) => one.checked)), [true, true, true, true]);
  await shoot(page, "editions-all");
  await ticks.getByRole("checkbox", { name: "Everything" }).uncheck();
  let asked = 0;
  page.on("dialog", (dialog) => ((asked += 1), dialog.accept(join(folder, "exam.pdf"))));
  await box.getByRole("button", { name: "Export…" }).click();

  // One is there already: nothing is lost without a question, and Enter loses nothing.
  const question = page.getByRole("alertdialog", { name: "Replace 1 file?" });
  await question.getByText("exam - Questions.pdf").waitFor();
  await page.keyboard.press("Enter");
  await question.waitFor({ state: "detached" });
  assert.deepEqual(await readdir(folder), ["exam - Questions.pdf"]);
  assert.equal(await readFile(join(folder, "exam - Questions.pdf"), "utf8"), "Mine.");

  await ask();
  await ticks.getByRole("checkbox", { name: "Everything" }).uncheck();
  await box.getByRole("button", { name: "Export…" }).click();
  await question.getByRole("button", { name: "Replace" }).click();
  const told = page.locator("[data-told]", { hasText: "Exported 3 files to" });
  await told.getByText("exam - Paper.pdf, exam - Questions.pdf, exam - Answer booklet.pdf").waitFor();
  await told.getByText("Paper: One solution was left out.").waitFor();
  assert.equal(await told.getByRole("button", { name: "Open", exact: true }).count(), 0, "there is no one file to open");
  await told.getByRole("button", { name: "Show in folder" }).waitFor();
  assert.equal(asked, 2, "the name is asked once each time");
  assert.deepEqual((await readdir(folder)).sort(), ["exam - Answer booklet.pdf", "exam - Paper.pdf", "exam - Questions.pdf"]);
  for (const name of await readdir(folder)) assert.match(await readFile(join(folder, name), "latin1"), /^%PDF/);

  // Nothing ticked is nothing to export.
  await ask();
  for (const one of await ticks.getByRole("checkbox").all()) await one.uncheck();
  await box.getByText("Check at least one edition.").waitFor();
  assert.ok(await box.getByRole("button", { name: "Export…" }).isDisabled());
  await page.close();
});

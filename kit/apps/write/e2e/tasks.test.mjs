// decker Write from end to end: whole tasks as a scientist does them, with the keyboard, each
// from its first key to the words in the file. What they guard is the way between the steps:
// where the caret goes, what a key does next (`docs/dev/audits/2026-12-ergonomics.md`).

import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfMethod, atEndOfSecondParagraph, caretAtRest, save, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Runs a command from the palette by its name, with the keyboard. */
async function command(page, name) {
  await page.keyboard.press("Control+Shift+P");
  await page.getByRole("dialog").getByRole("textbox").waitFor();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
}

test("after a figure is put in, its caption is typed at once, and Enter goes on with the text", async () => {
  const { page, file } = await rig.open(TEXT);
  const picture = join(await mkdtemp(join(tmpdir(), "decker-picture-")), "tank.svg");
  await writeFile(picture, '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40"/></svg>');
  await atEndOfMethod(page);
  page.once("dialog", (dialog) => dialog.accept(picture));
  await command(page, "Figure");
  // The page says where the caret is: nothing is drawn yet for a caption without words.
  await page.getByText("Caption", { exact: true }).waitFor();
  await page.keyboard.type("The wave tank.");
  await page.keyboard.press("Enter");
  await page.keyboard.type("It is long.");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /!\[The wave tank\.\]\(figures\/tank\.svg\)/);
  assert.match(text, /\n\nIt is long\.\n/);
  await page.close();
});

test("the palette finds a command by another word for it, and says the word", async () => {
  const { page } = await rig.open(TEXT);
  const field = page.getByRole("textbox", { name: "Search commands" });
  for (const [typed, name] of [["margin", "Document and layout"], ["print", "Export as PDF…"], ["image", "Figure…"], ["theorem", "Paragraph style…"]]) {
    await page.keyboard.press("Control+Shift+p");
    await field.fill(typed);
    assert.match(await page.getByRole("dialog").getByRole("option").first().innerText(), new RegExp(`^${name}`), typed);
    await page.keyboard.press("Escape");
  }
  // The list of paragraph styles takes the keyboard.
  await command(page, "theorem");
  await until(() => page.evaluate(() => document.activeElement?.getAttribute("aria-label") === "Paragraph style"), "the list of styles");
  await page.close();
});

test("the palette gives the command whose name is typed before those that start like it", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfSecondParagraph(page);
  await command(page, "table");
  await page.keyboard.type("Depth");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\| *Depth/);
  await page.close();
});

test("a presentation is not opened as an empty document: Write says which program opens it", async () => {
  const { page } = await rig.open(TEXT);
  const talk = await mkdtemp(join(tmpdir(), "decker-talk-"));
  await writeFile(join(talk, "presentation.toml"), 'title = "Waves"\n');
  await page.goto(page.url().replace(/open=[^&]*/, `open=${encodeURIComponent(talk)}`));
  await until(async () => /decker Stage/.test(await page.getByRole("alert").innerText()), "the reason");
  await page.close();
});

/** Whether the field that takes what is typed on the pages has the keyboard. */
const inText = (page) => page.evaluate(() => document.activeElement?.matches("textarea.field") ?? false);

test("an equation without a label is referred to by @: it gets one, in the same step", async () => {
  const { page, file } = await rig.open(`${TEXT}\n$$ P = rho g $$\n`);
  await atEndOfMethod(page);
  await page.keyboard.type(" See @eq");
  await page.getByRole("option", { name: /eq:P/ }).waitFor();
  await page.keyboard.press("Enter");
  await page.keyboard.type(" here.");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /See @eq:P here\./);
  assert.match(text, /\$\$ P = rho g \$\$ \{#eq:P\}/);
  await page.close();
});

test("a name that nothing has says so", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.type(" @airy");
  await page.getByText("No match for “airy”").waitFor();
  await page.keyboard.type(" ");
  await page.getByText("No match for").waitFor({ state: "detached" });
  await page.close();
});

test("LaTeX typed in the field of a formula becomes Typst math, and the text goes on after it", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.type(" Here ");
  await page.keyboard.press("Control+m");
  await until(() => page.evaluate(() => document.activeElement?.closest(".inspector") !== null), "the field of the formula");
  await page.keyboard.type("\\frac{a}{b}");
  await page.keyboard.press("Enter");
  await until(() => inText(page), "the keyboard back in the text");
  await page.keyboard.type(" is it.");
  await save(page);
  assert.match(await readFile(file, "utf8"), /Here \$a\/b\$ is it\./);
  await page.close();
});

test("F6 goes from panel to panel, a panel opened by a command has the keyboard, Escape gives it back", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await command(page, "Document and layout");
  const pane = () => page.evaluate(() => document.activeElement?.closest("[data-pane]")?.dataset.pane ?? "");
  // A key waits for what the keys before it did: the panel has the keyboard a moment later.
  const comesTo = (name) => until(async () => (await pane()) === name, `the keyboard in ${name}`);
  await comesTo("whole");
  await page.keyboard.press("Escape");
  await until(() => inText(page), "the keyboard back in the text");
  await page.keyboard.press("F6");
  await comesTo("whole");
  await page.keyboard.press("F6");
  await comesTo("outline");
  await page.keyboard.press("Shift+F6");
  await comesTo("whole");
  await page.close();
});

test("the menus are used from the keyboard: F10, the arrows, Enter", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("F10");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowDown");
  await page.locator('[data-menu-command="insertAppendix"]').waitFor();
  await page.locator('[data-menu-command="insertAppendix"]').focus();
  await page.keyboard.press("Enter");
  await until(() => inText(page), "the keyboard back in the text");
  await page.keyboard.type("Details");
  await save(page);
  assert.match(await readFile(file, "utf8"), /# Details \{[^}]*appendix/);
  await page.close();
});

test("what was exported is opened or shown in its folder from the message, with the keyboard too", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  const folder = await mkdtemp(join(tmpdir(), "decker-export-"));
  const target = join(folder, "paper.pdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await page.keyboard.press("Control+Shift+E");
  await page.locator("[data-pdf-dialog]").getByRole("button", { name: "Export…" }).click();
  const told = page.locator("[data-told]");
  await told.getByText(target).waitFor();
  // Tab goes there and Enter presses the button: neither is typing, which would close the message.
  for (let stops = 0; stops < 60; stops += 1) {
    await page.keyboard.press("Tab");
    if (await told.locator("button:focus").count()) break;
  }
  await told.getByRole("button", { name: "Open", exact: true }).focus();
  await page.keyboard.press("Enter");
  await told.getByRole("button", { name: "Show in folder" }).click();
  // The page notes what it would open (see the harness).
  const opened = () => page.evaluate(() => globalThis.deckerAddresses ?? []);
  await until(async () => (await opened()).length === 2, "both to be opened");
  assert.deepEqual(await opened(), [`file://${target}`, `file://${folder}/`]);
  await told.waitFor();
  await page.close();
});

test("a message that something was exported goes with the next key", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper.pdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await page.keyboard.press("Control+Shift+E");
  await page.locator("[data-pdf-dialog]").getByRole("button", { name: "Export…" }).click();
  await page.getByText(target).waitFor();
  await page.keyboard.type("x");
  await page.getByText(target).waitFor({ state: "detached" });
  await page.close();
});

test("the page does not move when the find bar comes over it, nor when it goes", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  // The outline has put the heading near the top of the view.
  await caretAtRest(page);
  // As the next frame draws it. The window puts the page back in the frame in which the bar comes or
  // goes: between the two, `getBoundingClientRect` gives a place that is never seen.
  const drawnTop = (sheet) =>
    new Promise((resolve) => {
      const observer = new IntersectionObserver(([seen]) => {
        observer.disconnect();
        resolve(seen.boundingClientRect.top);
      });
      observer.observe(sheet);
    });
  const top = () => page.locator(".sheet").first().evaluate(drawnTop);
  const still = async (what) => {
    const now = await top();
    assert.ok(Math.abs(now - before) < 1, `${what}: ${before} became ${now}`);
  };
  const before = await top();
  await page.keyboard.press("Control+f");
  await page.getByRole("search").waitFor();
  await still("the bar is there");
  await page.keyboard.press("Escape");
  await page.getByRole("search").waitFor({ state: "detached" });
  await still("the bar is gone");
  await page.close();
});

test("a panel with little in it leaves its room to the others, and its button closes it", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await command(page, "Document and layout");
  await page.locator("[data-pane=whole] textarea").first().waitFor();
  await command(page, "Problems");
  const height = (pane) => page.locator(`[data-pane=${pane}]`).evaluate((box) => box.getBoundingClientRect().height);
  await until(async () => (await page.locator("[data-pane=problems]").count()) === 1, "the list of problems");
  assert.ok((await height("whole")) > 3 * (await height("problems")), "the long panel has the room");
  await page.locator("[data-pane=problems]").getByRole("button", { name: "Close panel" }).click();
  await page.locator("[data-pane=problems]").waitFor({ state: "detached" });
  // One types on.
  await page.keyboard.type(" On.");
  await page.locator("[data-status=saved]", { hasText: "Not saved" }).waitFor();
  await page.close();
});

test("a second equation put in while the first shows is the one that is typed", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  const field = page.locator("[data-pane=inspector] textarea.code");
  for (const formula of ["a = 1", "b = 2"]) {
    await command(page, "Equation");
    await until(async () => (await page.evaluate(() => document.activeElement?.matches("[data-pane=inspector] textarea"))) && (await field.inputValue()) === "x", "the field of the new equation");
    await field.fill(formula);
    // Another is asked for with the first still selected.
    await until(async () => (await page.locator("[data-status=saved]").innerText()) !== "", "the status");
  }
  await page.keyboard.press("Escape");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.ok(/a = 1/.test(text) && /b = 2/.test(text), text);
  await page.close();
});

// decker Write from end to end: the panels of the inspector for headings, figures and tables.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";
import { atEndOfMethod, menu, save, savedMatching, selectLastWord, status, TEXT, unfold } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** An SVG picture somewhere on the disk, and its path. */
async function picture(name) {
  const elsewhere = await mkdtemp(join(tmpdir(), "decker-picture-"));
  const path = join(elsewhere, name);
  await writeFile(path, '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40"/></svg>');
  return path;
}

test("F4 in ordinary text shows the panel, and what is typed next is still in the text", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.keyboard.press("F4");
  const panel = page.getByRole("region", { name: "Properties" });
  await panel.getByText("Select a formula").waitFor();
  await page.keyboard.type(" One.");
  // After a click in the panel, which has no field, too.
  await panel.getByText("Select a formula").click();
  await page.keyboard.type(" Two.");
  // From a field of the panel of the document, F4 is the way back to the text.
  await menu(page, "View", "toggleDocument");
  await page.getByRole("region", { name: "Document" }).getByLabel("Date").click();
  await page.keyboard.press("F4");
  await page.keyboard.type(" Three.");
  await save(page);
  assert.match(await readFile(file, "utf8"), /The second paragraph\.\sOne\.\sTwo\.\sThree\./);
  await page.close();
});

test("what is typed right after F4 in a field of a panel is in the text, however late the session answers", async () => {
  const { page, file } = await rig.open(TEXT, {}, { prepare: (page) => lateMessages(page, '"type":"(Now|Shown|Delta)"', 400) });
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await menu(page, "View", "toggleDocument");
  const date = page.getByRole("region", { name: "Document" }).getByLabel("Date");
  for (const [day, word] of [["1 May", " One."], ["2 May", " Two."]]) {
    await date.click();
    await page.keyboard.press("Control+a");
    await page.keyboard.type(day);
    await page.keyboard.press("F4");
    // At once: the answer of the session is still on its way.
    await page.keyboard.type(word);
  }
  // The status is late here too: the file is what tells that it was saved.
  await page.keyboard.press("Control+s");
  const written = /date = "2 May"[^]*The second paragraph\.\sOne\.\sTwo\./;
  await until(async () => written.test(await readFile(file, "utf8")), "both words in the text and the second date");
  await page.close();
});

test("two F4 pressed before the session answers the first each go back to the text from the properties", async () => {
  const { page, file } = await rig.open(TEXT, {}, { prepare: (page) => lateMessages(page, '"type":"(Now|Shown|Delta)"', 400) });
  await atEndOfMethod(page);
  // F4 goes to the properties of the heading, and its label is typed there.
  await page.keyboard.press("F4");
  const label = page.getByRole("region", { name: "Properties" }).getByLabel("Label", { exact: true });
  await label.waitFor();
  for (const [name, word] of [["sec:one", " One"], ["sec:two", " Two"]]) {
    await label.click();
    await page.keyboard.press("Control+a");
    await page.keyboard.type(name);
    await page.keyboard.press("F4");
    // At once: the answer of the session is still on its way.
    await page.keyboard.type(word);
  }
  await page.keyboard.press("Control+s");
  const written = /## Method One Two \{#sec:two\}/;
  await until(async () => written.test(await readFile(file, "utf8")), "both words in the heading and the second label");
  await page.close();
});

test("the status bar offers the properties of a heading, and F4 goes to them and back", async () => {
  const { page } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Properties" });
  const chip = page.locator("[data-status=properties]");
  await atEndOfMethod(page);
  await until(async () => (await chip.count()) === 1, "the button of the heading's properties");
  assert.equal((await chip.innerText()).trim(), "Heading properties");
  // In ordinary text, nothing is offered.
  await page.keyboard.press("ArrowDown");
  await until(async () => (await chip.count()) === 0, "no button in a paragraph");
  await page.keyboard.press("ArrowUp");
  await until(async () => (await chip.count()) === 1, "the button again");
  // F4 opens the panel with the keyboard in it; the button goes while the panel shows.
  await page.keyboard.press("F4");
  await until(async () => panel.evaluate((element) => element.contains(document.activeElement)), "the keyboard in the panel");
  assert.equal(await chip.count(), 0);
  // F4 again gives the keyboard back to the page; the panel stays.
  await page.keyboard.press("F4");
  await until(async () => !(await panel.evaluate((element) => element.contains(document.activeElement))), "the keyboard back");
  assert.equal(await panel.count(), 1);
  await page.close();
});

test("a heading is made unnumbered and starts the appendices", async () => {
  const { page, file } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Properties" });
  await atEndOfMethod(page);
  await menu(page, "View", "toggleInspector");
  await panel.getByLabel("Numbered").uncheck();
  await panel.getByLabel("Start of appendices").check();
  await savedMatching(page, file, /## Method \{\.unnumbered \.appendix\}/);
  await page.close();
});

test("a figure gets a second panel, alt text, a crop, and a landscape page across the columns", async () => {
  const { page, file } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Properties" });
  await atEndOfMethod(page);
  page.once("dialog", async (dialog) => dialog.accept(await picture("tank.svg")));
  await menu(page, "Insert", "insertFigure");
  await panel.getByText("figures/tank.svg").waitFor();
  await panel.getByLabel("Alt text").fill("A tank");
  await panel.getByLabel("Alt text").press("Tab");
  await panel.getByRole("spinbutton", { name: "Left" }).fill("2");
  await panel.getByRole("spinbutton", { name: "Left" }).press("Tab");
  await panel.getByLabel("Landscape page").check();
  await panel.getByLabel("Span all columns").check();
  const second = await picture("pump.svg");
  page.once("dialog", (dialog) => dialog.accept(second));
  await panel.getByRole("button", { name: "Add panel…" }).click();
  await until(async () => (await panel.getByText("figures/pump.svg").count()) === 1, "the second panel");
  const text = await savedMatching(page, file, /::: \{\.subfigures \.landscape \.wide\}/);
  assert.match(text, /!\[\]\(figures\/tank\.svg\)\{alt="A tank" trim="2 0 0 0"\}/);
  assert.match(text, /!\[\]\(figures\/pump\.svg\)/);
  await page.close();
});

test("a table gets a column width, a landscape page, and two merged cells that are split again", async () => {
  const { page, file } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Properties" });
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.getByRole("menuitem", { name: "Table", exact: true }).click();
  await page.getByRole("menuitem", { name: "Insert table" }).click();
  await menu(page, "View", "toggleInspector");
  await panel.getByLabel("Column width (%)").fill("40");
  await panel.getByLabel("Column width (%)").press("Tab");
  await panel.getByRole("button", { name: "Merge right" }).click();
  await panel.getByLabel("Landscape page").check();
  await savedMatching(page, file, /: \{\.landscape widths="40% - -" header="1" spans="0,0,1,2"\}/);
  // Split again, the merge is gone from the file.
  await panel.getByRole("button", { name: "Split cell" }).click();
  const text = await savedMatching(page, file, /widths="40% - -"/);
  assert.doesNotMatch(text, /spans=/);
  await page.close();
});

test("rows and columns are added and deleted from the panel of the table", async () => {
  const { page, file } = await rig.open("| Site | Depth |\n| --- | --- |\n| North | 4 |\n");
  const cell = page.locator(".sheet img").first();
  await cell.click();
  await page.keyboard.press("Control+Home");
  const panel = page.getByRole("complementary").filter({ has: page.getByRole("heading", { name: "Table" }) });
  await page.keyboard.press("F4");
  const press = (name) => panel.getByRole("button", { name, exact: true }).click();
  await press("Insert row below");
  await press("Insert column right");
  await savedMatching(page, file, /\| Site \| +\| Depth \|\n(\|.*\n){2,3}\| North \|/);
  await press("Delete column");
  await savedMatching(page, file, /^\|\s*\| Depth \|/m);
  await press("Delete column");
  // The last column stays: a table has one.
  await until(() => panel.getByRole("button", { name: "Delete column", exact: true }).isDisabled(), "the button of the last column");
  await page.close();
});

test("margins, running heads and the sizes of titles are set in the panel of the document", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  const field = async (name, value) => {
    await panel.getByLabel(name, { exact: true }).fill(value);
    await panel.getByLabel(name, { exact: true }).press("Tab");
  };
  await unfold(page);
  await field("Top margin", "3cm");
  await field("Header center", "{section}");
  await field("Heading 1 size", "20pt");
  await panel.locator("[data-field=captions-kind]").selectOption("table");
  await field("Word", "Chart");
  await panel.getByLabel("Equation numbers left").check();
  const text = await savedMatching(page, file, /top = "30mm"/);
  assert.match(text, /center = "\{section\}"/);
  assert.match(text, /"20pt"/);
  assert.match(text, /\[layout\.captions\.kinds\.table\][^[]*name = "Chart"/);
  assert.match(text, /equations_left = true/);
  await page.close();
});

test("the words of the selection and of the section are counted, F1 lists the keys, Save as keeps a copy", async () => {
  const { page } = await rig.open(TEXT);
  await selectLastWord(page);
  await until(async () => (await status(page, "selected")) === "1 word selected", "the words of the selection");
  await until(async () => (await status(page, "section")) === "4 in this section", "the words of the section");

  await page.keyboard.press("F1");
  const keys = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await keys.getByText("Ctrl+Shift+S").waitFor();
  await keys.getByText("Ctrl+K", { exact: true }).waitFor();
  await page.keyboard.press("Escape");
  await keys.waitFor({ state: "hidden" });

  // In a browser the folder is asked with a prompt: the test answers it.
  const copy = join(await mkdtemp(join(tmpdir(), "decker-copy-")), "copy.dkw");
  page.once("dialog", (dialog) => dialog.accept(copy));
  await page.keyboard.press("Control+Shift+s");
  await until(async () => {
    try {
      return execFileSync("unzip", ["-p", copy, "document.md"], { encoding: "utf8" }).includes("The second paragraph.");
    } catch {
      return false;
    }
  }, "the copy to be written");
  await page.close();
});

test("the panel does not go on showing the heading the caret has left, however late it is told of it", async () => {
  const { page } = await rig.open(TEXT, {}, { prepare: (made) => lateMessages(made, '"type":"Block"') });
  const panel = page.getByRole("region", { name: "Properties" });
  await atEndOfMethod(page);
  await page.keyboard.press("F4");
  await panel.getByRole("checkbox", { name: "Numbered" }).waitFor();
  await page.keyboard.press("F4");
  // Down in the paragraph, up in the heading, and down again before the heading is told.
  await page.keyboard.press("ArrowDown");
  await panel.getByRole("checkbox", { name: "Numbered" }).waitFor({ state: "detached" });
  await page.keyboard.press("ArrowUp");
  await until(async () => (await page.locator("select").first().inputValue()) !== "", "the heading");
  await page.keyboard.press("ArrowDown");
  await page.waitForTimeout(900);
  assert.equal(await panel.getByRole("checkbox", { name: "Numbered" }).count(), 0);
  await page.close();
});

test("a new author is typed at once, name after name, with spaces in them", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  const add = panel.getByRole("button", { name: "Add author" });
  await add.click();
  await page.keyboard.type("Ana Maria Lopes");
  await add.click();
  await page.keyboard.type("Ben Roe");
  await page.keyboard.press("Tab");
  // A third one, asked for twice, is still one: it has no name yet.
  await add.click();
  await add.click();
  assert.equal(await panel.locator("[data-author-name]").count(), 3);
  await savedMatching(page, file, /name = "Ana Maria Lopes"[\s\S]*name = "Ben Roe"/);
  await page.close();
});

test("a click on the title or on an author goes to its field, and what is typed is the title", async () => {
  const head = '+++\ntitle = "On tides"\nabstract = "A summary."\n\n[[authors]]\nname = "Ana Roe"\n+++\n\n';
  const { page, file } = await rig.open(head + TEXT);
  /** Clicks in the middle of the page, at a height given as a part of the page. */
  const click = async (part) => {
    const box = await page.locator("[data-page='0']").boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + part * box.height);
  };
  /** The part of the title block whose field has the keyboard. */
  const field = () => page.evaluate(() => document.activeElement?.dataset.titlePart ?? null);
  // Down the page from its top: the title is the first thing met, then the authors.
  const met = [];
  for (let part = 0.08; part < 0.3; part += 0.01) {
    await click(part);
    await page.waitForTimeout(80);
    const now = await field();
    if (now && met.at(-1) !== now) met.push(now);
    if (now === "Title") await page.keyboard.press("Control+a");
    if (now === "Title" && met.length === 1) await page.keyboard.type("Of tides");
    if (met.length === 3) break;
  }
  assert.deepEqual(met, ["Title", "Authors", "Summary"]);
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /title = "Of tides"/);
  assert.match(text, /# Introduction\n\nThe first paragraph\./);
  await page.close();
});

test("the list of problems, once closed, stays closed until it is asked for", async () => {
  const { page } = await rig.open("# Start\n\nSee [@nobody].\n\nThe end.\n");
  const problems = page.locator("[data-pane=problems]");
  const count = page.locator("[data-status=problems]");
  await problems.waitFor();
  assert.equal(await count.count(), 0, "the list itself says it");
  await problems.getByRole("button", { name: "Close" }).click();
  await until(async () => (await count.innerText()) === "1 problem", "how many there are");
  // Changes, and one problem more.
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" More. $speed$ ");
  await until(async () => (await count.innerText()) === "2 problems", "one more");
  assert.equal(await problems.count(), 0, "still closed");
  await count.click();
  await problems.waitFor();
  await page.close();
});

test("the groups of the layout fold, stay as they were left, and show a mark when one is not the base layout's", async () => {
  const { page } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await panel.locator("[data-group]").first().waitFor();
  const open = () => panel.locator("[data-group] legend button[aria-expanded=true]").allInnerTexts();
  assert.deepEqual((await open()).map((title) => title.trim()), ["Page", "Text"]);
  assert.equal(await panel.locator("[data-changed]").count(), 0, "nothing is changed yet");
  await unfold(page, "Headings");
  await panel.getByLabel("Heading 1 size", { exact: true }).fill("31pt");
  await panel.getByRole("button", { name: "Page", exact: true }).press("Enter");
  await panel.getByRole("button", { name: "Headings", exact: true }).click();
  // The mark of the folded group is said in words too.
  await panel.getByRole("button", { name: "Headings Changed from the base layout" }).waitFor();
  assert.equal(await panel.locator("[data-changed]").count(), 1);
  await page.locator("[data-pane=whole] [data-close-panel]").click();
  await menu(page, "View", "toggleDocument");
  await panel.locator("[data-group]").first().waitFor();
  assert.deepEqual((await open()).map((title) => title.trim()), ["Text"]);
  await page.close();
});

test("Document and layout gives the keyboard to its panel, open already or not, and never closes it", async () => {
  const { page } = await rig.open(TEXT);
  const inside = () => page.evaluate(() => document.activeElement?.closest("[data-pane]")?.getAttribute("data-pane") === "whole");
  for (const time of ["closed", "open"]) {
    await atEndOfMethod(page);
    await menu(page, "View", "toggleDocument");
    await until(inside, `the keyboard in the panel that was ${time}`);
    assert.equal(await page.locator("[data-pane=whole]").count(), 1);
  }
  await page.close();
});

test("what the palette finds by another word is shown in its group, with the keyboard, even if the panel was open", async () => {
  const { page, file } = await rig.open(TEXT, {}, { prepare: (made) => lateMessages(made, "", 250) });
  const find = async (words) => {
    await page.keyboard.press("Control+Shift+p");
    await page.keyboard.type(words);
    await page.keyboard.press("Enter");
  };
  // Typed at once: the letters wait for the field.
  await atEndOfMethod(page);
  await find("footer");
  await page.keyboard.type("Draft");
  await page.keyboard.press("Tab");
  const panel = page.getByRole("region", { name: "Document" });
  await until(async () => (await panel.getByLabel("Footer left", { exact: true }).inputValue()) === "Draft", "the words in the footer");
  await atEndOfMethod(page);
  await find("heading size");
  await until(() => page.evaluate(() => document.activeElement?.getAttribute("data-field") === "headings.sizes.0"), "the field of the size");
  // One that does nothing now: what it needs is shown.
  await atEndOfMethod(page);
  await find("left-hand");
  await until(() => page.evaluate(() => document.activeElement?.getAttribute("data-field") === "page.two_sided"), "the field it needs");
  await atEndOfMethod(page);
  await find("author");
  await until(() => page.evaluate(() => document.activeElement?.getAttribute("data-title-part") === "Authors"), "the authors");
  const text = await savedMatching(page, file, /left = "Draft"/);
  assert.match(text, /## Method\n/);
  await page.close();
});

test("the title of a panel stays over its whole width while the panel scrolls", async () => {
  const { page } = await rig.open(TEXT);
  /** Scrolls a panel, and says what is at the four corners of its title. */
  const covered = (panel) =>
    panel.evaluate((side) => {
      const title = side.querySelector("h2");
      const scrolls = (one) => (one.scrollHeight > one.clientHeight + 40 && getComputedStyle(one).overflowY !== "visible" ? one : one.parentElement && scrolls(one.parentElement));
      const area = scrolls(title.parentElement);
      area.scrollTop = 30;
      const box = area.getBoundingClientRect();
      const { top, bottom } = title.getBoundingClientRect();
      const [left, right] = [box.left + area.clientLeft + 1, box.left + area.clientLeft + area.clientWidth - 2];
      const at = [left, right].flatMap((x) => [top + 1, bottom - 2].map((y) => document.elementFromPoint(x, y)));
      return { scrolled: area.scrollTop, stays: Math.abs(top - box.top) < 2, over: at.map((one) => one === title || one?.tagName) };
    });
  const whole = { scrolled: 30, stays: true, over: [true, true, true, true] };
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await panel.locator("[data-group]").first().waitFor();
  assert.deepEqual(await covered(panel), whole, "the panel of the document");
  await page.locator("[data-pane=whole] [data-close-panel]").click();
  // The properties, in a window too low for them.
  await page.setViewportSize({ width: 1300, height: 300 });
  await page.keyboard.press("F4");
  const inspector = page.locator("[data-pane=inspector]");
  // The title is there before the fields under it.
  const fills = () => inspector.evaluate((side) => [side, ...side.querySelectorAll("*")].some((one) => one.querySelector("h2") && one.scrollHeight > one.clientHeight + 40 && getComputedStyle(one).overflowY !== "visible"));
  await until(fills, "the properties to be taller than the window");
  assert.deepEqual(await covered(inspector), whole, "the properties");
  await page.close();
});

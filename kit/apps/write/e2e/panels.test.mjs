// decker Write from end to end: the panels of the inspector for headings, figures and tables.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfMethod, menu, savedMatching, selectLastWord, status, TEXT } from "./steps.mjs";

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
  await panel.getByLabel("Starts the appendices").check();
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
  await panel.getByLabel("What the picture shows, for those who cannot see it").fill("A tank");
  await panel.getByLabel("What the picture shows, for those who cannot see it").press("Tab");
  await panel.getByRole("spinbutton", { name: "Left" }).fill("2");
  await panel.getByRole("spinbutton", { name: "Left" }).press("Tab");
  await panel.getByLabel("On a landscape page").check();
  await panel.getByLabel("Across the columns").check();
  const second = await picture("pump.svg");
  page.once("dialog", (dialog) => dialog.accept(second));
  await panel.getByRole("button", { name: "Add a panel…" }).click();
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
  await page.getByRole("menuitem", { name: "Table", exact: true }).nth(1).click();
  await menu(page, "View", "toggleInspector");
  await panel.getByLabel("Width of this column, in percent of the table").fill("40");
  await panel.getByLabel("Width of this column, in percent of the table").press("Tab");
  await panel.getByRole("button", { name: "Merge with the cell on the right" }).click();
  await panel.getByLabel("On a landscape page").check();
  await savedMatching(page, file, /: \{\.landscape widths="40% - -" header="1" spans="0,0,1,2"\}/);
  // Split again, the merge is gone from the file.
  await panel.getByRole("button", { name: "Split the merged cell" }).click();
  const text = await savedMatching(page, file, /widths="40% - -"/);
  assert.doesNotMatch(text, /spans=/);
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
  await field("Margin, top", "3cm");
  await field("Head, centre", "{section}");
  await field("Size of section titles", "20pt");
  await field("Tables are called", "Chart");
  await panel.getByLabel("Equation numbers on the left").check();
  const text = await savedMatching(page, file, /top = "30mm"/);
  assert.match(text, /center = "\{section\}"/);
  assert.match(text, /"20pt"/);
  assert.match(text, /table_name = "Chart"/);
  assert.match(text, /equations_left = true/);
  await page.close();
});

test("the words of the selection and of the section are counted, F1 lists the keys, Save as keeps a copy", async () => {
  const { page } = await rig.open(TEXT);
  await selectLastWord(page);
  await until(async () => (await status(page, "selected")) === "1 selected", "the words of the selection");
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

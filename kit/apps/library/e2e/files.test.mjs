// The files of a bibliography in decker Library: any file attached, described, found again and removed;
// papers stored in one folder under the names of a pattern; many dropped at once, and completed.

import assert from "node:assert/strict";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { LIBRARY, pdf } from "./samples.mjs";

/** The record the registry of the tests has for a made-up paper. */
const record = (doi, title) => ({
  type: "article-journal",
  DOI: doi,
  title,
  author: [{ family: "Müller", given: "Zoé" }],
  "container-title": "Journal of Nowhere",
  issued: { "date-parts": [[2011]] },
});

let rig;
before(async () => {
  rig = await start({ records: { "10.5555/one": record("10.5555/one", "Storms: a first look at $\\alpha$"), "10.5555/two": record("10.5555/two", "Calm seas") } });
});
after(() => rig.stop());

const read = (file) => readFile(file, "utf8");
const button = (page, name) => page.getByRole("button", { name, exact: true });
const rows = (page) => page.locator(".entries [role=option]");
const entry = (page, key) => page.getByRole("article", { name: key, exact: true });
/** Answers the next questions for a path, in order. */
function answer(page, ...paths) {
  page.on("dialog", (dialog) => dialog.accept(paths.shift() ?? ""));
}

/** Drops files on what `where` finds, or on nothing. Each is a name and a text. */
async function drop(page, files, where = null) {
  const box = where ? await where.boundingBox() : { x: -9, y: -9, width: 0, height: 0 };
  const at = { clientX: box.x + box.width / 2, clientY: box.y + Math.min(20, box.height / 2) };
  await page.evaluate(
    ([files, at]) => {
      const data = new DataTransfer();
      for (const [name, text] of files) data.items.add(new File([text], name));
      window.dispatchEvent(new DragEvent("dragover", { dataTransfer: data, cancelable: true, ...at }));
      window.dispatchEvent(new DragEvent("drop", { dataTransfer: data, cancelable: true, ...at }));
    },
    [files, at],
  );
}

/** Chooses in the options that files are kept in the folder, under the names of the pattern of years. */
async function keepInFolder(page) {
  await button(page, "Settings").click();
  const box = page.getByRole("dialog", { name: "Settings" });
  await box.getByRole("checkbox", { name: "Keep in folder" }).check();
  await box.getByRole("combobox", { name: "File names" }).selectOption({ index: 1 });
  assert.equal(await box.getByRole("textbox", { name: "Name pattern" }).inputValue(), "[year]_[auth:ascii]_[title:snake:ascii]");
  await box.getByRole("button", { name: "Apply" }).click();
  await box.waitFor({ state: "detached" });
}

test("any file is attached to an entry, described, found again and removed, and stays on the disk", async () => {
  const { page, file, folder } = await rig.open(LIBRARY);
  await mkdir(join(folder, "data"));
  await writeFile(join(folder, "data", "runs.xlsx"), "numbers");
  answer(page, join(folder, "data", "runs.xlsx"), join(folder, "data", "moved.xlsx"));
  await rows(page).filter({ hasText: "Channels of Made-Up" }).click();
  const files = entry(page, "poe2002").getByRole("region", { name: "Files" });
  await button(page, "Attach file…").click();
  await files.getByText("runs.xlsx").waitFor();
  assert.ok((await read(file)).includes("file = {:data/runs.xlsx:Excel 2007+}") || /file\s+= \{:data\/runs\.xlsx:Excel 2007\+\}/.test(await read(file)), await read(file));
  await files.getByRole("button", { name: "Describe" }).click();
  await page.keyboard.type("Measured heights");
  await page.keyboard.press("Enter");
  await files.getByRole("listitem", { name: "Measured heights" }).waitFor();
  // The file moves: it stays in the list until the person says where it is.
  await writeFile(join(folder, "data", "moved.xlsx"), "numbers");
  await writeFile(file, (await read(file)).replace("data/runs.xlsx", "data/gone.xlsx"));
  await files.getByText("Missing", { exact: true }).waitFor();
  assert.equal(await files.getByRole("button", { name: "Open", exact: true }).count(), 0);
  await files.getByRole("button", { name: "Locate…" }).click();
  await until(async () => (await read(file)).includes("Measured heights:data/moved.xlsx"), "the new place");
  await files.getByRole("button", { name: "Show in folder" }).waitFor();
  await files.getByRole("button", { name: "Remove" }).click();
  await page.getByText(/still on your disk/).waitFor();
  assert.ok(existsSync(join(folder, "data", "moved.xlsx")));
  assert.ok(!(await read(file)).includes("moved.xlsx"));
  await page.close();
});

test("a file dropped on an entry goes to it, and a program is only shown in its folder", async () => {
  const { page, file } = await rig.open(LIBRARY);
  const row = rows(page).filter({ hasText: "Channels of Made-Up" });
  await row.waitFor();
  await drop(page, [["plot.py", "print()"]], row);
  await page.getByText("plot.py attached to poe2002").waitFor();
  await row.click();
  const files = entry(page, "poe2002").getByRole("region", { name: "Files" });
  await files.getByRole("button", { name: "Show in folder" }).waitFor();
  assert.equal(await files.getByRole("button", { name: "Open", exact: true }).count(), 0);
  // So does a PDF, on the line and on the entry shown, whatever it is about.
  await drop(page, [["slides.pdf", pdf("doi:10.5555/tides.1")]], row);
  await page.getByText("slides.pdf attached to poe2002").waitFor();
  await until(async () => /plot\.py:PY;:papers\/slides\.pdf:PDF/.test(await read(file)), "both files");
  // Beside the lines, it finds or makes its entry; so do papers dropped together, whatever is under them.
  const count = await rows(page).count();
  await drop(page, [["alone.pdf", pdf("A paper about sand")]], page.locator(".middle .status"));
  await page.getByText(/New entry from PDF/).waitFor();
  await until(async () => (await rows(page).count()) === count + 1, "its entry");
  await drop(page, [["one.pdf", pdf("A paper about ice")], ["two.pdf", pdf("A paper about snow")]], row);
  await until(async () => (await rows(page).count()) === count + 3, "an entry for each");
  await page.close();
});

test("the pages of an entry are one button, with a menu when there are several", async () => {
  const { page } = await rig.open(LIBRARY.replace("doi      = {10.5555/tides.1},", "doi      = {10.5555/tides.1},\n  url      = {https://nowhere.example/tides},"));
  await rows(page).filter({ hasText: "Tidal bores" }).first().click();
  await entry(page, "roe2001").getByRole("button", { name: "Open link" }).click();
  const menu = page.getByRole("menu", { name: "Open link" });
  await menu.getByText("nowhere.example", { exact: true }).waitFor();
  await menu.getByText("doi.org", { exact: true }).waitFor();
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  await rows(page).filter({ hasText: "Channels of Made-Up" }).click();
  await entry(page, "poe2002").waitFor();
  assert.equal(await button(page, "Open link").count(), 0);
  await page.close();
});

test("many papers dropped at once are stored by the pattern, completed, renamed, and one step to undo", async () => {
  const { page, file, folder } = await rig.open(LIBRARY);
  await rows(page).first().waitFor();
  await keepInFolder(page);
  await drop(page, [
    ["1.pdf", pdf("doi:10.5555/one")],
    ["2.pdf", pdf("doi:10.5555/two")],
    ["3.pdf", pdf("doi:10.5555/one")],
    ["4.pdf", "not a PDF"],
    ["5.pdf", pdf("no number at all")],
    ["6.pdf", pdf("doi:10.5555/tides.1")],
    ["7.docx", "x"],
  ]);
  const result = page.getByRole("status", { name: "Result" });
  await result.waitFor();
  const said = await result.innerText();
  for (const line of ["3 entries added", "1 attached to entries you had", "1 already in your library", "1 new without a DOI", "1 not added", "1 not a PDF: 7.docx", "copied files stay", "4.pdf"]) {
    assert.ok(said.includes(line), `${line}: ${said}`);
  }
  await page.getByRole("heading", { name: "3 selected" }).waitFor();
  const stored = await readdir(join(folder, "papers"));
  assert.equal(stored.length, 4, stored.join(" "));
  assert.ok(stored.includes("2001_Roe_Tidal_bores_in_a_narrow_channel.pdf"), stored.join(" "));

  // The new ones are chosen: completed one after the other, once the person allowed it.
  await button(page, "Complete from DOI").click();
  await button(page, "Allow lookups").click();
  await result.getByText("2 entries completed").waitFor();
  await result.getByText("1 without a DOI or an arXiv ID").waitFor();
  assert.ok((await read(file)).includes("Calm seas"));
  await button(page, "Rename by pattern").click();
  const box = page.getByRole("dialog", { name: "Rename by pattern" });
  await box.getByText("2 files to rename").waitFor();
  await box.getByRole("button", { name: "Rename by pattern" }).click();
  await page.getByText("2 files renamed").waitFor();
  const renamed = await readdir(join(folder, "papers"));
  assert.ok(renamed.includes("2011_Muller_Calm_seas.pdf") && renamed.includes("2011_Muller_Storms_a_first_look_at.pdf"), renamed.join(" "));
  await button(page, "Undo").click();
  await until(async () => (await readdir(join(folder, "papers"))).sort().join() === stored.sort().join(), "the old names");
  await button(page, "Undo").click();
  await until(async () => !(await read(file)).includes("Calm seas"), "nothing completed");
  await button(page, "Undo").click();
  await until(async () => (await read(file)) === LIBRARY, "the library of the start, in one step");
  assert.equal((await readdir(join(folder, "papers"))).length, 4, "the copies stay");
  await page.close();
});

test("a drop of many can be stopped, and what was added stays", async () => {
  const { page } = await rig.open(LIBRARY);
  await rows(page).first().waitFor();
  await drop(page, Array.from({ length: 150 }, (_, rank) => [`${rank}.pdf`, pdf(`Paper ${rank} doi:10.5555/many.${rank}`)]));
  await page.getByRole("group", { name: "Progress" }).getByRole("button", { name: "Cancel" }).click();
  const result = page.getByRole("status", { name: "Result" });
  await result.getByText(/left when you canceled/).waitFor();
  const added = Number(/(\d+) entr/.exec(await result.innerText())?.[1] ?? 0);
  assert.ok(added < 150);
  await until(async () => (await rows(page).count()) > 0 && (await page.getByText(`${4 + added} of ${4 + added}`).count()) === 1, "the entries added");
  await page.close();
});

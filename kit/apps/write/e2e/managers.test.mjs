// decker Write from end to end: the managers in windows of their own. The notation manager
// opens as a second page on the session of the document, a notation added there is used in
// the document and shows at once in both; a work cited from the bibliography's own page
// lands in the document; the managers dock beside the pages and detach again; closing the
// document closes their windows; two documents have managers of their own.
//
// A browser page stands for a window of the app (the Tauri side is in the smoke test).

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { basename, join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfSecondParagraph, menu, save, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const BOOK = "@book{knuth1984,\n  author = {Knuth, Donald E.},\n  title = {The {TeX}book},\n  publisher = {Addison-Wesley},\n  year = 1984\n}\n";

/** The text of a file of the folder, or nothing when it is not there. */
const read = (folder, name) => readFile(join(folder, name), "utf8").catch(() => "");

/** Chooses a command of a menu of the main page and gives the page it opened. */
async function opens(page, title, command) {
  const [popup] = await Promise.all([page.waitForEvent("popup"), menu(page, title, command)]);
  // An error in the window fails the test that caused it, as in the main page.
  popup.on("pageerror", (error) => {
    throw error;
  });
  return popup;
}

/** Fills the form of a new notation in a panel and saves it. */
async function addNotation(panel, name) {
  await panel.getByRole("button", { name: "New notation" }).click();
  const form = panel.getByRole("form", { name: "New notation" });
  await form.getByLabel("Name").fill(name);
  await form.getByLabel("Symbol in Typst").fill("bold(u)");
  await form.getByLabel("Symbol in LaTeX").fill("\\mathbf{u}");
  await form.getByLabel("What it stands for").fill("Flow velocity");
  await form.getByRole("button", { name: "Save" }).click();
}

test("the notation manager opens in a window of its own and what it does shows in the document", async () => {
  const { page, file, folder } = await rig.open(TEXT, {}, { docked: false });
  const popup = await opens(page, "View", "toggleNotations");

  // Beside the pages there is nothing: the window has it. Its title names the document, and
  // the search box has the keyboard.
  assert.equal(await page.getByRole("region", { name: "Notations" }).count(), 0);
  const panel = popup.getByRole("region", { name: "Notations" });
  await panel.waitFor();
  await until(async () => (await popup.title()) === `Notations — ${basename(folder)}`, "the title of the window");
  await until(
    () => popup.evaluate(() => document.activeElement?.getAttribute("aria-label") === "Search the notations"),
    "the search box to have the keyboard",
  );
  // Escape does not close the window.
  await popup.keyboard.press("Escape");
  assert.equal(popup.isClosed(), false);

  // Add a notation in the window and use it at the caret of the main page.
  await addNotation(panel, "velocity");
  const entry = panel.getByRole("article", { name: "velocity" });
  await entry.waitFor();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.velocity]"), "the notation in the file");
  await atEndOfSecondParagraph(page);
  await entry.getByRole("button", { name: "Insert" }).click();
  await until(async () => (await entry.innerText()).includes("1 uses"), "the use to be counted in the window");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$velocity\$/);
  // The window asked the main one to show the place and take the keyboard.
  await until(() => page.evaluate(() => document.activeElement?.tagName === "TEXTAREA"), "the pages to have the keyboard");

  // The other way: one undo in the main page takes the use away, and the window knows.
  await page.keyboard.press("Control+z");
  await until(async () => (await entry.innerText()).includes("Unused"), "the window to follow the undo");
  await page.close();
});

test("a work is cited from the bibliography's own window", async () => {
  const { page, file } = await rig.open(TEXT, {}, { docked: false });
  const popup = await opens(page, "View", "toggleBibliography");
  const panel = popup.getByRole("region", { name: "Bibliography" });
  await panel.getByRole("button", { name: "Paste BibTeX" }).click();
  await panel.getByLabel("BibTeX or CSL-JSON to add").fill(BOOK);
  await panel.getByRole("button", { name: "Add the works" }).click();
  const work = panel.getByRole("article", { name: "knuth1984" });
  await work.waitFor();

  await atEndOfSecondParagraph(page);
  await work.getByRole("button", { name: "Cite", exact: true }).click();
  await until(async () => (await work.innerText()).includes("1 citations"), "the citation to be counted in the window");
  await save(page);
  assert.match(await readFile(file, "utf8"), /@knuth1984/);

  // "Go to" a use: the main page takes the keyboard back, though the click was in the window.
  await page.locator("textarea").evaluate((field) => field.blur());
  await work.getByRole("button", { name: /1 citations/ }).click();
  await work.locator(".uses button").first().click();
  await until(() => page.evaluate(() => document.activeElement?.tagName === "TEXTAREA"), "the pages to have the keyboard");
  await page.close();
});

test("Insert > New notation opens the window on its form, once", async () => {
  const { page } = await rig.open(TEXT, {}, { docked: false });
  const popup = await opens(page, "Insert", "newNotation");
  await popup.getByRole("form", { name: "New notation" }).waitFor();
  // The window is there: asking again brings it, with the form, and makes no second one.
  await popup.getByRole("button", { name: "Cancel" }).click();
  await menu(page, "Insert", "newNotation");
  await popup.getByRole("form", { name: "New notation" }).waitFor();
  assert.equal(page.context().pages().length, 2);
  await page.close();
});

test("a manager is docked beside the pages and detached again, and the choice is kept", async () => {
  const { page } = await rig.open(TEXT, {}, { docked: false });
  const popup = await opens(page, "View", "toggleNotations");
  await popup.getByRole("region", { name: "Notations" }).waitFor();

  // Dock: the window goes and the panel is beside the pages.
  const closed = popup.waitForEvent("close");
  await popup.getByRole("button", { name: "Dock" }).click();
  await closed;
  const docked = page.getByRole("region", { name: "Notations" });
  await docked.waitFor();

  // Docked, the command shows and hides the panel (it opens no window).
  await menu(page, "View", "toggleNotations");
  await docked.waitFor({ state: "detached" });
  await menu(page, "View", "toggleNotations");
  await docked.waitFor();
  assert.equal(page.context().pages().length, 1);

  // Detach: the panel leaves the pages and a window has it.
  const [second] = await Promise.all([
    page.waitForEvent("popup"),
    docked.getByRole("button", { name: "Open in its own window" }).click(),
  ]);
  await second.getByRole("region", { name: "Notations" }).waitFor();
  await docked.waitFor({ state: "detached" });
  await page.close();
});

test("closing the document closes the windows of its managers", async () => {
  const { page } = await rig.open(TEXT, {}, { docked: false });
  const notations = await opens(page, "View", "toggleNotations");
  const bibliography = await opens(page, "View", "toggleBibliography");
  await notations.getByRole("region", { name: "Notations" }).waitFor();
  await bibliography.getByRole("region", { name: "Bibliography" }).waitFor();
  const gone = [notations.waitForEvent("close"), bibliography.waitForEvent("close")];
  await page.close();
  await Promise.all(gone);
});

test("the usual shortcut closes a manager's window", async () => {
  const { page } = await rig.open(TEXT, {}, { docked: false });
  const popup = await opens(page, "View", "toggleBibliography");
  await popup.getByRole("region", { name: "Bibliography" }).waitFor();
  const closed = popup.waitForEvent("close");
  // The window goes while the key is still being pressed: the press may end with the page gone.
  await popup.keyboard.press("Control+w").catch(() => {});
  await closed;
  await page.close();
});

test("two documents have managers of their own", async () => {
  const first = await rig.open(TEXT, {}, { docked: false });
  const second = await rig.open(TEXT, {}, { docked: false });
  const one = await opens(first.page, "View", "toggleNotations");
  const two = await opens(second.page, "View", "toggleNotations");
  await addNotation(one.getByRole("region", { name: "Notations" }), "pressure");
  await one.getByRole("article", { name: "pressure" }).waitFor();
  await until(async () => (await read(first.folder, "notations.toml")).includes("pressure"), "the file of the first");
  // The second window shows its own document's notations: none.
  await two.getByRole("region", { name: "Notations" }).waitFor();
  assert.equal(await two.getByRole("article", { name: "pressure" }).count(), 0);
  assert.equal(await read(second.folder, "notations.toml").then((text) => text.includes("pressure")), false);
  assert.notEqual(await one.title(), await two.title());
  await first.page.close();
  await second.page.close();
});

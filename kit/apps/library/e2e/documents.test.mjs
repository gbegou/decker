// decker Library and decker Write at once, on one host: an entry goes from the person's library
// to the document and is cited there, "Cited in" follows the document, its summary shows beside
// the citation, and a notation is inserted.

import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { LIBRARY, NOTATIONS } from "./samples.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const button = (page, name) => page.getByRole("button", { name, exact: true });
/** Saves the document, once its window knows that something changed. */
async function saved(paper) {
  const said = () => paper.locator("[data-status=saved]").innerText();
  await until(async () => (await said()) !== "Saved", "the change in the document");
  await paper.keyboard.press("Control+s");
  await until(async () => (await said()) === "Saved", "the save");
}

const TEXT = "+++\ntitle = \"Bores\"\n+++\n\nA first paragraph.\n\nA second one.\n";

test("an entry is cited in the document that is open, and the document keeps its own copy", async () => {
  const { page: paper, folder } = await rig.document(TEXT);
  const { page, file } = await rig.open(LIBRARY);
  await page.getByText("Use as my library").click();
  await page.getByText("My library", { exact: true }).waitFor();
  await page.locator(".entries [role=option]").filter({ hasText: "Tidal bores" }).first().click();
  await paper.locator(".sheet img").first().click({ position: { x: 300, y: 200 } });
  await paper.keyboard.press("Control+End");
  await button(page, "Cite").click();
  await page.getByText(/^Cited in/).last().waitFor();
  await paper.locator(".sheet img").first().click({ position: { x: 300, y: 700 } });
  await saved(paper);
  await until(async () => (await readFile(join(folder, "document.md"), "utf8")).includes("@roe2001"), "the citation");
  const subset = await readFile(join(folder, "references.bib"), "utf8");
  assert.ok(subset.includes("Journal of Nowhere") && !subset.includes("comment") && !subset.includes("jon"), subset);

  // The library is reduced to what the document cites.
  await page.getByRole("navigation", { name: "Filters" }).getByRole("button", { name: /^decker-e2e-paper/ }).click();
  await until(async () => (await page.locator(".entries [role=option]").count()) === 1, "the entry cited");

  // One that the document has with another content is asked about.
  await writeFile(join(folder, "references.bib"), subset.replace("Tidal bores", "TIDAL BORES"));
  await until(async () => {
    await button(page, "Add to document").click();
    return page.getByText(/different content/).isVisible();
  }, "the question");
  await button(page, "Keep document version").click();

  // The summary of the library shows beside the citation in the text.
  await paper.bringToFront();
  await paper.keyboard.press("Control+End");
  await paper.keyboard.press("Shift+ArrowLeft");
  await paper.getByRole("region", { name: "Library summary" }).getByText("the bore keeps").waitFor();

  // A change of the library shows in its own window, and in the manager of the document.
  await paper.getByRole("menuitem", { name: "View", exact: true }).click();
  const [manager] = await Promise.all([paper.waitForEvent("popup"), paper.locator("[data-menu-command=toggleBibliography]").click()]);
  await manager.getByRole("button", { name: "Library", exact: true }).click();
  await manager.getByRole("article", { name: "poe2002" }).waitFor();
  await writeFile(file, LIBRARY.replace("Channels of Made-Up Islands", "Channels Elsewhere"));
  await manager.getByText("Channels Elsewhere").waitFor();
  await page.getByRole("button", { name: /^All entries/ }).click();
  await page.getByText("Channels Elsewhere").waitFor();
  await paper.close();
  await page.close();
});

test("a key that is cited changes only once the person said where, and the open document follows", async () => {
  const { page: paper, folder } = await rig.document(`+++\nbibliography = ["r.bib"]\n+++\n\nSee [@roe2001] and @roe2001.\n`, { "r.bib": "@article{roe2001,\n  title = {Tidal bores},\n}\n" });
  const library = LIBRARY.replace("Tidal Bores in a Narrow Channel", "Sand of a Bay");
  const { page, file } = await rig.open(library);
  await page.locator(".entries").focus();
  await page.keyboard.press("Control+a");
  await button(page, "Regenerate citation keys").click();
  const box = page.getByRole("dialog", { name: "Regenerate citation keys" });
  await box.getByText(/^roe2001 → roe2001tidal: cited 2 times in decker-e2e-paper/).waitFor();
  assert.equal(await readFile(file, "utf8"), library, "nothing yet");
  await button(page, "Cancel").click();
  await button(page, "Regenerate citation keys").click();
  await button(page, "Change uncited only").click();
  await until(async () => (await readFile(file, "utf8")).includes("@book{poe2002channels,"), "the others changed");
  assert.ok((await readFile(file, "utf8")).includes("@article{roe2001,"));
  await button(page, "Regenerate citation keys").click();
  await box.getByRole("checkbox", { name: "Update open documents" }).waitFor();
  await button(page, "Change all").click();
  await page.getByText(/changed, also in decker-e2e-paper/).waitFor();
  await until(async () => (await readFile(join(folder, "r.bib"), "utf8")).includes("@article{roe2001tidal,"), "the document's copy");
  await saved(paper);
  assert.match(await readFile(join(folder, "document.md"), "utf8"), /\[@roe2001tidal\] and @roe2001tidal\./);
  await paper.keyboard.press("Control+z");
  await until(async () => (await readFile(join(folder, "r.bib"), "utf8")).includes("@article{roe2001,"), "one step back");

  // The same key with another content: both are kept, and the citation is of the one that came.
  await button(page, "Undo").click();
  await until(async () => (await readFile(file, "utf8")).includes("@article{roe2001,"), "the key of the library again");
  await page.locator(".entries [role=option]").filter({ hasText: "Tidal bores" }).first().click();
  await page.getByRole("article", { name: "roe2001", exact: true }).waitFor();
  await button(page, "Add to document").click();
  await button(page, "Keep both").click();
  await page.getByText(/^In decker-e2e-paper.* as roe2001tidal/).waitFor();
  const copy = await readFile(join(folder, "r.bib"), "utf8");
  assert.ok(copy.includes("@article{roe2001,") && copy.includes("@article{roe2001tidal,"), copy);
  await paper.close();
  await page.close();
});

test("a key typed over one that is cited is asked about, and the open document follows", async () => {
  const { page: paper, folder } = await rig.document(`+++\nbibliography = ["r.bib"]\n+++\n\nSee [@poe2002].\n`, { "r.bib": "@book{poe2002,\n  title = {Channels},\n}\n" });
  const { page, file } = await rig.open(LIBRARY);
  await page.locator(".entries [role=option]").filter({ hasText: "Channels of Made-Up" }).click();
  await page.keyboard.press("Enter");
  const form = page.getByRole("form", { name: "Edit" });
  await form.locator(".key input").fill("poe2002maps");
  await form.getByRole("button", { name: "Save" }).click();
  const box = page.getByRole("dialog", { name: "Change citation key" });
  await box.getByText(/^poe2002 → poe2002maps: cited 1 time in decker-e2e-paper/).waitFor();
  assert.equal(await box.getByRole("button", { name: "Change uncited only" }).count(), 0, "there is one");
  assert.equal(await readFile(file, "utf8"), LIBRARY, "nothing yet");
  // Cancel leaves the form as it was typed.
  await box.getByRole("button", { name: "Cancel" }).click();
  await box.waitFor({ state: "detached" });
  assert.equal(await form.locator(".key input").inputValue(), "poe2002maps");
  await form.getByRole("button", { name: "Save" }).click();
  await box.getByRole("button", { name: "Change citation key" }).click();
  await page.getByText(/changed, also in decker-e2e-paper/).waitFor();
  await page.getByRole("article", { name: "poe2002maps" }).waitFor();
  assert.ok((await readFile(file, "utf8")).includes("@book{poe2002maps,"));
  await until(async () => (await readFile(join(folder, "r.bib"), "utf8")).includes("@book{poe2002maps,"), "the document's copy");
  await saved(paper);
  assert.match(await readFile(join(folder, "document.md"), "utf8"), /\[@poe2002maps\]/);
  await paper.close();
  await page.close();
});

test("a key an assistant proposes for a cited entry is asked about, and the open document follows", async () => {
  const { page: paper, folder } = await rig.document(`+++\nbibliography = ["r.bib"]\n+++\n\nSee [@poe2002].\n`, { "r.bib": "@book{poe2002,\n  title = {Channels},\n}\n" });
  const { page, file } = await rig.open(LIBRARY);
  await page.getByText("Use as my library").click();
  await page.getByText("My library", { exact: true }).waitFor();
  const assistant = rig.assistant();
  const said = await assistant.ask("propose_entry", { key: "poe2002", new_key: "poe2002maps", why: "Clearer." });
  await page.locator(".entries [role=option]").filter({ hasText: "Channels of Made-Up" }).click();
  await button(page, "Review").click().catch((error) => assert.fail(`${said}\n${error}`));
  const review = page.getByRole("form", { name: "Proposed changes to poe2002" });
  await review.getByLabel("Use Citation key").check();
  await review.getByRole("button", { name: "Apply" }).click();
  const box = page.getByRole("dialog", { name: "Change citation key" });
  await box.getByText(/^poe2002 → poe2002maps: cited 1 time in decker-e2e-paper/).waitFor();
  assert.equal(await readFile(file, "utf8"), LIBRARY, "nothing yet");
  // Cancel leaves the proposal as the person had it.
  await box.getByRole("button", { name: "Cancel" }).click();
  await box.waitFor({ state: "detached" });
  assert.ok(await review.getByLabel("Use Citation key").isChecked());
  await review.getByRole("button", { name: "Apply" }).click();
  await box.getByRole("button", { name: "Change citation key" }).click();
  await page.getByRole("article", { name: "poe2002maps" }).waitFor();
  await until(async () => (await readFile(join(folder, "r.bib"), "utf8")).includes("@book{poe2002maps,"), "the document's copy");
  await saved(paper);
  assert.match(await readFile(join(folder, "document.md"), "utf8"), /\[@poe2002maps\]/);
  assert.ok((await readFile(file, "utf8")).includes("@book{poe2002maps,"));
  assistant.stop();
  await paper.close();
  await page.close();
});

test("a merge asks about the citations of the entry that goes, and the open document follows", async () => {
  const { page: paper, folder } = await rig.document(`+++\nbibliography = ["r.bib"]\n+++\n\nSee [@roe-copy].\n`, { "r.bib": "@article{roe-copy,\n  title = {Tidal Bores},\n}\n" });
  const { page, file } = await rig.open(LIBRARY);
  await page.getByRole("button", { name: "Duplicates 2" }).click();
  const rows = page.locator(".entries [role=option]");
  await rows.first().click();
  await rows.last().click({ modifiers: ["Control"] });
  await page.getByRole("button", { name: "Merge…" }).click();
  const review = page.getByRole("form", { name: "Merge into roe2001" });
  await review.getByRole("button", { name: "Merge", exact: true }).click();
  const box = page.getByRole("dialog", { name: "Merge" });
  await box.getByText(/^roe-copy → roe2001: cited 1 time in decker-e2e-paper/).waitFor();
  assert.equal(await readFile(file, "utf8"), LIBRARY, "nothing yet");
  // Cancel leaves the comparison as it was.
  await box.getByRole("button", { name: "Cancel" }).click();
  await box.waitFor({ state: "detached" });
  await review.getByRole("button", { name: "Merge", exact: true }).click();
  await box.getByRole("button", { name: "Merge", exact: true }).click();
  await page.getByText(/changed, also in decker-e2e-paper/).waitFor();
  assert.ok(!(await readFile(file, "utf8")).includes("roe-copy"));
  await until(async () => (await readFile(join(folder, "r.bib"), "utf8")).includes("@article{roe2001,"), "the document's copy");
  await saved(paper);
  assert.match(await readFile(join(folder, "document.md"), "utf8"), /\[@roe2001\]/);
  await paper.close();
  await page.close();
});

test("the manager of the document keeps both entries of one key, when the person says so", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await page.getByText("Use as my library").click();
  await page.getByText("My library", { exact: true }).waitFor();
  const { page: paper, folder } = await rig.document(`+++\nbibliography = ["r.bib"]\n+++\n\nSee [@poe2002].\n`, { "r.bib": "@book{poe2002,\n  title = {Another book},\n}\n" });
  await paper.getByRole("menuitem", { name: "View", exact: true }).click();
  const [manager] = await Promise.all([paper.waitForEvent("popup"), paper.locator("[data-menu-command=toggleBibliography]").click()]);
  await manager.getByRole("button", { name: "Library", exact: true }).click();
  const entry = manager.getByRole("article", { name: "poe2002" });
  await entry.waitFor();
  await entry.getByRole("button", { name: "Add to document" }).click();
  await manager.getByRole("button", { name: "Keep both", exact: true }).click();
  await until(async () => (await readFile(join(folder, "r.bib"), "utf8")).includes("@book{poe2002channels,"), "both entries");
  const copy = await readFile(join(folder, "r.bib"), "utf8");
  assert.ok(copy.includes("Another book") && copy.includes("Channels of Made-Up Islands"), copy);
  assert.equal(await readFile(file, "utf8"), LIBRARY, "the library is as it was");
  await paper.close();
  await page.close();
});

test("without the program, the button of the document says why no window opens", async () => {
  const { page } = await rig.document(TEXT);
  await page.getByRole("button", { name: "Bibliography library" }).first().click();
  await page.getByText(/Could not open decker Library/).waitFor();
  await page.close();
});

test("the bibliography opens the notations and another file, each in a window of its own", async () => {
  const { page, folder } = await rig.open(LIBRARY);
  const popup = async (name) => {
    const opening = page.context().waitForEvent("page");
    await page.getByRole("button", { name, exact: true }).click();
    const opened = await opening;
    await opened.waitForLoadState();
    return opened;
  };
  const notations = await popup("Notations");
  // There is none yet: the window asks for one.
  await notations.getByRole("button", { name: "Choose notation file…" }).waitFor();
  const other = join(folder, "other.toml");
  await writeFile(other, "");
  page.once("dialog", (dialog) => dialog.accept(other));
  const opened = await popup("Open file…");
  await opened.getByRole("heading", { level: 1, name: "other.toml" }).waitFor();
  await Promise.all([notations.close(), opened.close(), page.close()]);
});

test("two open documents of the same name are told apart by their folders", async () => {
  const text = "+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@roe2001].\n";
  const others = { "r.bib": "@article{roe2001,\n  title = {Tidal bores},\n}\n" };
  const { page: thesis } = await rig.document(text, others, "thesis/bores");
  const { page: draft } = await rig.document(text, others, "draft/bores");
  const { page } = await rig.open(LIBRARY.replace("Tidal Bores in a Narrow Channel", "Sand of a Bay"));
  const cited = page.getByRole("navigation", { name: "Filters" });
  await cited.getByRole("button", { name: "bores (thesis)" }).waitFor();
  await cited.getByRole("button", { name: "bores (draft)" }).waitFor();
  await page.locator(".entries").focus();
  await page.keyboard.press("Control+a");
  await button(page, "Regenerate citation keys").click();
  const box = page.getByRole("dialog", { name: "Regenerate citation keys" });
  await box.getByText("cited 1 time in bores (thesis)").waitFor();
  await box.getByText("cited 1 time in bores (draft)").waitFor();
  await button(page, "Cancel").click();
  for (const one of [thesis, draft, page]) await one.close();
});

test("the notations of a file are listed, changed, exported and inserted", async () => {
  const { page: paper, folder } = await rig.document(TEXT);
  await paper.locator(".sheet img").first().click({ position: { x: 300, y: 200 } });
  await paper.keyboard.press("Control+End");
  const { page, file } = await rig.open(NOTATIONS, { kind: "Notations" });
  const panel = page.getByRole("region", { name: "Notations" });
  await panel.getByText("Same symbol, different meanings: depth, enthalpy").waitFor();
  assert.equal(await panel.getByText("Unused").count(), 0, "no document says so");
  await panel.getByRole("article", { name: "Fr" }).getByRole("button", { name: "Insert" }).click();
  await page.getByText(/^Inserted in/).waitFor();
  await saved(paper);
  await until(async () => (await readFile(join(folder, "notations.toml"), "utf8").catch(() => "")).includes("[notations.Fr]"), "the notation in the document");
  await panel.getByRole("article", { name: "enthalpy" }).getByRole("button", { name: "Delete" }).click();
  await until(async () => !(await readFile(file, "utf8")).includes("enthalpy"), "the change on the disk");
  await button(page, "Undo").click();
  await until(async () => (await readFile(file, "utf8")) === NOTATIONS, "the file as it was");

  await button(page, "Export…").click();
  const target = join(folder, "symbols.tex");
  page.on("dialog", (dialog) => dialog.accept(target));
  const box = page.getByRole("dialog", { name: "Export" });
  await box.getByLabel("Group").selectOption("Flow");
  await box.getByRole("button", { name: "Export…", exact: true }).click();
  await until(async () => (await readFile(target, "utf8").catch(() => "")).includes("\\mathrm{Fr}"), "the preamble");
  assert.ok(!(await readFile(target, "utf8")).includes("nthalpy"));
  await paper.close();
  await page.close();
});

test("the notations are reduced by their keywords and by the words searched for", async () => {
  const text = NOTATIONS.replace('units = "m"\n', 'units = "m"\nkeywords = ["bores"]\n').replace('{ en = "Enthalpy" }\n', '{ en = "Enthalpy" }\nkeywords = ["bores", "heat"]\n');
  const { page } = await rig.open(text, { kind: "Notations" });
  const shown = page.getByRole("region", { name: "Notations" }).getByRole("article");
  const words = page.getByRole("group", { name: "Filter by keyword" });
  await until(async () => (await shown.count()) === 4, "all of them");
  await words.getByRole("button", { name: /bores/ }).click();
  await until(async () => (await shown.count()) === 2, "those about bores");
  await page.getByRole("searchbox").fill("enthalpy");
  await until(async () => (await shown.count()) === 1, "with the word too");
  await page.close();
});

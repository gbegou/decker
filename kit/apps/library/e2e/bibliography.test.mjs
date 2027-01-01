// decker Library from end to end: a bibliography by itself. It is browsed with the keyboard,
// searched, changed, merged, exported; a PDF is dropped on it; a DOI is looked up once the
// person allowed it; the file on the disk keeps what nobody touched.

import assert from "node:assert/strict";
import { appendFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { LIBRARY, pdf } from "./samples.mjs";

/** The record the registry of the tests has for the made-up article. */
const RECORD = {
  type: "article-journal",
  DOI: "10.5555/tides.1",
  title: "Tidal bores in a narrow channel",
  author: [{ family: "Roe", given: "Anna" }],
  "container-title": "Journal of Nowhere",
  issued: { "date-parts": [[2001]] },
  volume: "13",
  issue: "4",
};

let rig;
before(async () => {
  rig = await start({ records: { "10.5555/tides.1": RECORD } });
});
after(() => rig.stop());

const read = (file) => readFile(file, "utf8");
const button = (page, name) => page.getByRole("button", { name, exact: true });
const rows = (page) => page.locator(".entries [role=option]");
/** The keys and names in the list, as they are read. */
const listed = (page) => rows(page).locator(".title").allInnerTexts();
/** Waits until the keyboard is in the list: after what was done, the arrows go through it. */
const inList = (page) => until(() => page.evaluate(() => document.activeElement?.classList.contains("entries") ?? false), "the keyboard in the list");
/** The side of the window that shows an entry. */
const entry = (page, key) => page.getByRole("article", { name: key, exact: true });
/** Answers the next questions for a path, in order. */
function answer(page, ...paths) {
  page.on("dialog", (dialog) => dialog.accept(paths.shift() ?? ""));
}

test("the list is walked through, searched and filtered without the mouse", async () => {
  const { page } = await rig.open(LIBRARY);
  await until(async () => (await rows(page).count()) === 4, "the entries");
  // The search has the keyboard from the start; the arrow goes to the list.
  await page.keyboard.type("author:roe copy");
  await until(async () => (await rows(page).count()) === 1, "the search");
  await page.keyboard.press("Control+a");
  await page.keyboard.type("ecoulement");
  assert.deepEqual(await listed(page), ["Écoulement d'un canal"], "accents do not count");
  await page.keyboard.press("Control+a");
  await page.keyboard.type("friction");
  await until(async () => (await rows(page).count()) === 1, "a word of the summary");
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  await page.keyboard.press("ArrowDown");
  await entry(page, "doe1999").waitFor();
  await page.keyboard.press("End");
  await page.keyboard.press("Home");
  await page.keyboard.press("Shift+ArrowDown");
  await page.getByRole("heading", { name: "2 selected" }).waitFor();
  await page.keyboard.press("Control+a");
  await page.getByRole("heading", { name: "4 selected" }).waitFor();
  // Back to the search with "/", then the filters.
  await page.keyboard.press("/");
  assert.equal(await page.evaluate(() => document.activeElement?.type), "search");
  await page.getByRole("button", { name: "Incomplete 1" }).click();
  assert.deepEqual(await listed(page), ["Écoulement d'un canal"]);
  await page.getByRole("button", { name: "Duplicates 2" }).click();
  assert.equal(await rows(page).count(), 2);
  await page.getByRole("button", { name: "channels 1", exact: true }).click();
  assert.deepEqual(await listed(page), ["Channels of Made-Up Islands"]);
  // An abbreviation shows its words, and the summary its formula.
  await button(page, "All entries 4").click();
  await rows(page).filter({ hasText: "Tidal bores" }).first().click();
  assert.match(await entry(page, "roe2001").innerText(), /Journal of Nowhere/);
  await entry(page, "roe2001").locator("img.math").waitFor();
  await entry(page, "roe2001").getByRole("button", { name: "[@poe2002]" }).click();
  await entry(page, "poe2002").waitFor();
  await page.close();
});

test("an entry is edited, its summary written, and the rest of the file stays as it was", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await rows(page).filter({ hasText: "Channels of Made-Up" }).click();
  await page.keyboard.press("Enter");
  const form = page.getByRole("form", { name: "Edit" });
  await form.getByLabel("Series").fill("Maps, 3");
  // Another entry is not opened over what was typed without a question.
  await rows(page).first().click();
  await page.getByRole("alert").getByRole("button").first().click();
  await form.getByRole("button", { name: "Save" }).click();
  await until(async () => (await read(file)).includes("series = {Maps, 3}"), "the field on the disk");

  await button(page, "Write summary").click();
  await page.keyboard.type("Has the *map* we need: $x^2$.");
  await page.getByRole("region", { name: "Preview" }).locator("em").waitFor();
  await page.keyboard.press("Control+Enter");
  await until(async () => (await read(file)).includes("comment = {Has the *map* we need: $x^2$.}"), "the summary");
  const now = await read(file);
  const changed = now.slice(now.indexOf("@book{"), now.indexOf("@article{roe-copy"));
  const before = LIBRARY.slice(LIBRARY.indexOf("@book{"), LIBRARY.indexOf("@article{roe-copy"));
  assert.equal(now.replace(changed, before), LIBRARY, "nothing else moved");

  // Undo has the steps of the file, the last first.
  await page.locator(".entries").focus();
  await page.keyboard.press("Control+z");
  await until(async () => !(await read(file)).includes("comment = {Has"), "one step back");
  await page.keyboard.press("Control+z");
  await until(async () => (await read(file)) === LIBRARY, "the file of the start");
  await page.close();
});

test("Escape over a summary or a pasted text asks before what was typed goes", async () => {
  const { page, file } = await rig.open(LIBRARY);
  const question = page.locator(".unsaved");
  await rows(page).filter({ hasText: "Channels of Made-Up" }).click();
  await button(page, "Write summary").click();
  await page.keyboard.type("Half a thought");
  await page.keyboard.press("Escape");
  await question.waitFor();
  assert.match(await question.innerText(), /poe2002/);
  // Enter goes on writing.
  await page.keyboard.press("Enter");
  await question.waitFor({ state: "detached" });
  assert.equal(await page.getByRole("textbox", { name: "Summary" }).inputValue(), "Half a thought");
  await button(page, "Save summary").click();
  await until(async () => (await read(file)).includes("comment = {Half a thought}"), "the summary");
  // Nothing typed: nothing asked.
  await button(page, "Edit summary").click();
  await page.keyboard.press("Escape");
  await button(page, "Edit summary").waitFor();
  assert.equal(await question.count(), 0);
  await button(page, "Import…").click();
  await page.locator("textarea.code").fill("@book{half");
  await rows(page).first().click();
  await question.waitFor();
  await question.getByRole("button").last().click();
  await page.locator("textarea.code").waitFor({ state: "detached" });
  await page.close();
});

test("a new entry gets a key by the pattern; several are given a keyword, renamed, deleted", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await page.keyboard.press("Control+n");
  const form = page.getByRole("form", { name: "New" });
  await form.getByLabel("Author").fill("Noe, Zoe");
  await form.getByLabel("Title *").fill("A new tide");
  await form.getByLabel("Year").fill("2020");
  await form.getByRole("button", { name: "Save" }).click();
  await entry(page, "noe2020new").waitFor();
  await inList(page);
  await page.keyboard.press("Home");
  await page.keyboard.press("Shift+ArrowDown");
  await page.getByRole("combobox", { name: "Add keyword" }).fill("TIDES");
  await button(page, "Add keyword").click();
  await until(async () => (await read(file)).match(/keywords.*tides/g)?.length === 3, "the spelling in use, twice more");
  await button(page, "Regenerate citation keys").click();
  // One of the two is cited in no open document, and neither is the other: nothing is asked.
  await until(async () => (await read(file)).includes("@inproceedings{doeecoulement,"), "a key by the pattern");
  await page.locator(".entries").focus();
  await page.keyboard.press("Delete");
  await until(async () => (await rows(page).count()) === 3, "two entries less");
  await button(page, "Undo").click();
  await until(async () => (await rows(page).count()) === 5, "both back in one step");
  await page.close();
});

test("a key that is taken gets a title word, and both entries can", async () => {
  const { page, file } = await rig.open("@book{poe2002,\n  title = {Channels of Islands},\n  author = {Poe, Bo},\n  year = 2002\n}\n");
  // The short pattern, from the ready-made ones.
  await button(page, "Settings").click();
  const options = page.getByRole("dialog", { name: "Settings" });
  await options.getByRole("combobox", { name: "Citation key pattern" }).selectOption({ label: "roe1981" });
  assert.equal(await options.locator("#pattern").inputValue(), "[auth:lower][year]");
  await options.getByRole("button", { name: "Apply" }).click();
  await options.waitFor({ state: "detached" });
  await page.keyboard.press("Control+n");
  const form = page.getByRole("form", { name: "New" });
  await form.getByLabel("Author").fill("Poe, Bo");
  await form.getByLabel("Title *").fill("The sand of a bay");
  await form.getByLabel("Year").fill("2002");
  await form.getByRole("button", { name: "Generate citation key" }).click();
  await until(async () => (await form.getByLabel("Citation key").inputValue()) === "poe2002sand", "a free key in the form");
  await form.getByLabel("Citation key").fill("");
  await form.getByRole("button", { name: "Save" }).click();
  const told = page.getByRole("status", { name: "New citation key" });
  await told.getByText("poe2002 was taken: new citation key poe2002sand").waitFor();
  await told.getByRole("button", { name: "Rename both" }).click();
  await until(async () => (await read(file)).includes("@book{poe2002channels,"), "the other one renamed");
  assert.ok((await read(file)).includes("{poe2002sand,"));
  await button(page, "Undo").click();
  await until(async () => (await read(file)).includes("@book{poe2002,"), "its key again");
  // The standard pattern again, for the tests that follow.
  await button(page, "Settings").click();
  await options.getByRole("combobox", { name: "Citation key pattern" }).selectOption({ label: "roe1981approximate" });
  await options.getByRole("button", { name: "Apply" }).click();
  await options.waitFor({ state: "detached" });
  await page.close();
});

test("two records of one work become one, with what each had", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await page.getByRole("button", { name: "Duplicates 2" }).click();
  await rows(page).first().click();
  await rows(page).last().click({ modifiers: ["Control"] });
  await button(page, "Merge…").click();
  const review = page.getByRole("form", { name: "Merge into roe2001" });
  // What only the other has is taken; what both have stays unless the person says.
  assert.equal(await review.getByLabel("Use Number").isChecked(), true);
  assert.equal(await review.getByLabel("Use Author").isChecked(), false);
  await review.getByRole("button", { name: "Merge", exact: true }).click();
  await entry(page, "roe2001").waitFor();
  await inList(page);
  const now = await read(file);
  assert.ok(now.includes("number = {3}") && !now.includes("roe-copy") && now.includes("x-shelf  = {B 12}"), now);
  await page.close();
});

test("a DOI is looked up only once the person said yes, and nothing is replaced without them", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await rows(page).filter({ hasText: "Tidal bores" }).first().click();
  await button(page, "Complete from DOI").click();
  const question = page.getByRole("alert");
  await question.waitFor();
  assert.match(await question.innerText(), /sends the DOI .* to doi\.org/);
  await page.waitForTimeout(300);
  assert.deepEqual(rig.asked, [], "nothing is sent before the yes");
  await question.getByRole("button", { name: "Allow lookups" }).click();
  const review = page.getByRole("form", { name: "Record found" });
  await review.waitFor();
  assert.deepEqual(rig.asked, [{ path: "/10.5555/tides.1", agent: "decker" }], "the identifier, and no more");
  assert.equal(await review.getByLabel("Use Volume").isChecked(), false, "12 is not replaced by 13");
  assert.equal(await review.getByLabel("Use Number").isChecked(), true);
  await review.getByRole("button", { name: "Apply" }).click();
  await until(async () => /number\s*= \{4\}/.test(await read(file)), "the number");
  assert.match(await read(file), /volume {3}= \{12\}/);

  // Pasted alone, an identifier is looked up; one nobody knows says so.
  await page.evaluate(() => {
    document.activeElement?.blur();
    const data = new DataTransfer();
    data.setData("text/plain", "https://doi.org/10.5555/none");
    window.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  });
  await page.getByRole("form", { name: "Look up DOI…" }).getByRole("alert").waitFor();
  assert.equal(rig.asked.length, 2);
  // And the choice can be taken back.
  await page.keyboard.press("Escape");
  await button(page, "Settings").click();
  await page.getByLabel("Allow doi.org lookups").uncheck();
  await page.getByRole("button", { name: "Apply", exact: true }).click();
  await button(page, "Look up DOI…").click();
  await page.getByLabel("DOI or arXiv ID").fill("10.5555/tides.1");
  await page.keyboard.press("Enter");
  await question.waitFor();
  assert.equal(rig.asked.length, 2);
  await page.close();
});

test("a PDF dropped on the window is an entry to complete, or joins the one there is", async () => {
  const { page, file, folder } = await rig.open(LIBRARY);
  const drop = (name, text) =>
    page.evaluate(
      ([name, text]) => {
        const data = new DataTransfer();
        data.items.add(new File([text], name, { type: "application/pdf" }));
        window.dispatchEvent(new DragEvent("dragover", { dataTransfer: data, cancelable: true }));
        window.dispatchEvent(new DragEvent("drop", { dataTransfer: data, cancelable: true }));
      },
      [name, text],
    );
  await drop("sand.pdf", pdf("Sand waves under a weak current"));
  await until(async () => (await rows(page).count()) === 5, "the entry of the paper");
  await page.getByText(/Missing:/).first().waitFor();
  await until(async () => (await read(file)).includes("sand.pdf"), "the file attached");
  await drop("bores.pdf", pdf("doi:10.5555/tides.1"));
  await page.getByText("PDF attached to roe2001").waitFor();
  assert.equal(await rows(page).count(), 5);
  await entry(page, "roe2001").getByRole("button", { name: "Open PDF" }).waitFor();
  await drop("notes.docx", "x");
  await page.getByRole("alert").getByText(/not a PDF/).waitFor();
  // Dropped as a file with a path, or named by the person.
  await writeFile(join(folder, "more.ris"), "TY  - JOUR\nAU  - Moe, Max\nTI  - More tides\nPY  - 2011\nER  - \n");
  answer(page, join(folder, "more.ris"));
  await button(page, "Import…").click();
  await button(page, "Choose files…").click();
  await until(async () => (await rows(page).count()) === 6, "the entry of the RIS file");
  await page.close();
});

test("a part of the library is exported, without the person's notes unless asked", async () => {
  const { page, folder } = await rig.open(LIBRARY);
  await page.getByRole("button", { name: "bores 1", exact: true }).click();
  const [plain, whole] = [join(folder, "part.bib"), join(folder, "whole.bib")];
  answer(page, plain, whole);
  for (const personal of [false, true]) {
    await button(page, "Export…").click();
    const box = page.getByRole("dialog", { name: "Export" });
    if (personal) await box.getByLabel("Summaries and file paths").check();
    await box.getByRole("button", { name: "Export…", exact: true }).click();
    await box.waitFor({ state: "detached" });
  }
  // The message says where, and opens it.
  await page.locator(".toast").getByRole("button", { name: "Show in folder" }).click();
  await until(async () => (await page.evaluate(() => globalThis.deckerAddresses?.at(-1))) === `file://${folder}/`, "the folder to be shown");
  const text = await read(plain);
  assert.ok(text.includes("@article{roe2001") && !text.includes("poe2002,\n") && !text.includes("comment"), text);
  assert.ok(text.includes("Journal of Nowhere"), "the abbreviation is written out");
  assert.match(await read(whole), /comment/);
  await page.close();
});

test("what another program writes shows, and loses nothing that is being typed", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await until(async () => (await rows(page).count()) === 4, "the entries");
  await appendFile(file, "\n@misc{else, title = {From another program}, year = 2020}\n");
  await until(async () => (await rows(page).count()) === 5, "the entry of the other program");
  // While a form is filled in, too: what was typed stays, and is saved in the new file.
  await rows(page).filter({ hasText: "Channels of Made-Up" }).click();
  await page.keyboard.press("Enter");
  const form = page.getByRole("form", { name: "Edit" });
  await form.getByLabel("Series").fill("Maps, 3");
  await appendFile(file, "\n@misc{more, title = {Another one}, year = 2021}\n");
  await until(async () => (await rows(page).count()) === 6, "the second entry");
  assert.equal(await form.getByLabel("Series").inputValue(), "Maps, 3");
  await form.getByRole("button", { name: "Save" }).click();
  await until(async () => (await read(file)).includes("series = {Maps, 3}"), "the field on the disk");
  assert.match(await read(file), /@misc\{more/);
  await page.close();
});

test("the keywords are renamed and merged from one list", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await button(page, "Edit keywords").click();
  // "channel" and "channels" look like one keyword.
  await page.getByRole("button", { name: /^Merge .* into channel/ }).click();
  // Both entries say the same word once the merge is on the disk.
  await until(async () => {
    const words = [...(await read(file)).matchAll(/keywords\s+= \{(channels?)\}/g)].map((found) => found[1]);
    return words.length === 2 && words[0] === words[1];
  }, "one keyword");
  // The button went with what it did: the keyboard is on the next one, not on nothing.
  await until(() => page.evaluate(() => document.activeElement?.closest(".keywords") !== null && document.activeElement?.tagName === "BUTTON"), "the keyboard in the keywords");
  await page.close();
});

test("the first time, a library is made or chosen; the profile is kept", async () => {
  const page = await rig.page();
  await button(page, "Bibliography").click();
  const folder = join(rig.settings, "mine");
  await mkdir(folder);
  answer(page, join(folder, "all"));
  await button(page, "New library…").click();
  await page.getByText("My library", { exact: true }).waitFor();
  assert.equal(await page.getByRole("heading", { level: 1 }).innerText(), "all.bib");
  await page.getByText("No entries yet.").waitFor();
  await button(page, "Settings").click();
  await page.getByLabel("Research profile").fill("I model tidal bores.");
  await button(page, "Add focus").click();
  await page.getByLabel("Keyword", { exact: true }).fill("tides");
  await page.getByLabel("Look for").fill("Which depths?");
  await page.getByRole("button", { name: "Apply", exact: true }).click();
  await page.getByRole("dialog", { name: "Settings" }).waitFor({ state: "detached" });
  await page.keyboard.press("F1");
  await page.getByRole("dialog", { name: "Keyboard shortcuts" }).waitFor();
  await page.keyboard.press("Escape");
  // The page keeps its library when it is loaded again.
  await page.reload();
  await page.getByRole("heading", { level: 1, name: "all.bib" }).waitFor();
  await page.close();
  // It is the person's now: the next window opens on it at once.
  const next = await rig.page();
  await button(next, "Bibliography").click();
  await button(next, "Settings").click();
  assert.equal(await next.getByLabel("Research profile").inputValue(), "I model tidal bores.");
  await next.close();
});

test("what an assistant proposes waits for the person, who takes a part of it", async () => {
  const { page, file } = await rig.open(LIBRARY);
  await page.getByText("Use as my library").click();
  await page.getByText("My library", { exact: true }).waitFor();
  const assistant = rig.assistant();
  const said = await assistant.ask("propose_entry", {
    key: "poe2002",
    summary: "**For you**: no bore in it. Compare [@roe2001].",
    fields: { publisher: "Another Press", address: "Nowhere" },
    why: "Read from the first page.",
  });
  await page.locator(".entries [role=option]").filter({ hasText: "Channels of Made-Up" }).click();
  await button(page, "Review").click().catch((error) => assert.fail(`${said}\n${error}`));
  assert.equal(await read(file), LIBRARY, "nothing is written before");
  const review = page.getByRole("form", { name: "Proposed changes to poe2002" });
  await review.getByText("Read from the first page.").waitFor();
  assert.equal(await review.getByLabel("Use Publisher").isChecked(), false);
  await review.getByRole("textbox", { name: "Summary" }).fill("No bore in it.");
  await review.getByRole("button", { name: "Apply" }).click();
  await until(async () => (await read(file)).includes("comment = {No bore in it.}"), "the summary, as the person left it");
  assert.match(await read(file), /publisher = \{Nowhere Press\}/);
  await review.waitFor({ state: "detached" });
  await button(page, "Review").waitFor({ state: "detached" });
  // Another key is offered beside the one there is, and is taken only when the person says so.
  await assistant.ask("propose_entry", { key: "poe2002", new_key: "poe2002maps", why: "Clearer." });
  await button(page, "Review").click();
  assert.equal(await review.getByLabel("Use Citation key").isChecked(), false);
  assert.ok(await review.getByRole("button", { name: "Apply" }).isDisabled());
  await review.getByLabel("Use Citation key").check();
  await review.getByRole("button", { name: "Apply" }).click();
  await entry(page, "poe2002maps").waitFor();
  assert.match(await read(file), /@book\{poe2002maps,/);
  assistant.stop();
  await page.close();
});

test("Save of a long form is always on the window", async () => {
  const { page } = await rig.open(LIBRARY);
  await page.setViewportSize({ width: 1280, height: 600 });
  await page.keyboard.press("Control+n");
  const save = page.locator(".bib-entry-form").getByRole("button", { name: "Save" });
  await save.waitFor();
  const bottom = await save.evaluate((button) => button.getBoundingClientRect().bottom);
  assert.ok(bottom < 600, `the button ends at ${bottom}`);
  // The keyboard goes through the fields, and each one stops above the button, also when keywords come over it.
  const top = await page.locator(".bib-entry-form .form-end").evaluate((row) => row.getBoundingClientRect().top);
  const atFocus = () => page.evaluate(() => ({ name: document.activeElement.getAttribute("aria-label") ?? `${document.activeElement.tagName} ${document.activeElement.closest("label")?.textContent} ${getComputedStyle(document.activeElement).scrollMarginBottom}`, bottom: document.activeElement.getBoundingClientRect().bottom }));
  const above = async () => {
    const at = await atFocus();
    assert.ok(at.bottom <= top, `${at.name} ends at ${at.bottom}, under the buttons that begin at ${top}`);
    return at;
  };
  await page.getByLabel("Author *").click();
  for (let count = 0; (await above()).name !== "Add keyword"; count += 1) {
    assert.ok(count < 30, "the keywords are reached");
    await page.keyboard.press("Tab");
  }
  for (const word of ["tides", "a long keyword of an estuary", "another long keyword of a river", "sand"]) {
    await page.keyboard.type(word);
    await page.keyboard.press("Enter");
    await until(async () => (await atFocus()).bottom <= top, "the box of the keywords in sight");
  }
  await page.close();
});

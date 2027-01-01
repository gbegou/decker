// The scenes of decker Library: what `walk.mjs` takes pictures of.

import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { LIBRARY, NOTATIONS, pdf } from "../library/e2e/samples.mjs";

/** A library file in a folder of its own; gives its path. */
async function kept(name, content) {
  const file = join(await mkdtemp(join(tmpdir(), "decker-looks-library-")), name);
  await writeFile(file, content);
  return file;
}

const press = (page, name) => page.getByRole("button", { name, exact: true }).first().click();

export const libraryScenes = {
  async bibliography({ open, step }) {
    const page = await open({ kind: "Bibliography", path: await kept("library.bib", LIBRARY) });
    const rows = page.locator(".entries [role=option]");
    await step("list", () => rows.nth(3).waitFor());
    await step("entry", () => rows.filter({ hasText: "Tidal bores" }).first().click());
    await step("summary", () => press(page, "Edit summary"));
    await page.keyboard.press("Escape");
    await step("edit", () => press(page, "Edit"));
    await page.keyboard.press("Escape");
    await step("several", async () => {
      await rows.nth(0).click();
      await rows.nth(1).click({ modifiers: ["Control"] });
    });
    await step("help", () => page.keyboard.press("F1"));
    await page.keyboard.press("Escape");
    for (const name of ["Look up DOI…", "Edit keywords", "Duplicates 2"]) {
      await step(name.toLowerCase().replace(/\W+/g, "-"), () => press(page, name));
      await page.keyboard.press("Escape");
    }
  },
  // The boxes and questions of a library: each is closed before the next.
  async dialogs({ open, step }) {
    const page = await open({ kind: "Bibliography", path: await kept("library.bib", LIBRARY) });
    await page.locator(".entries [role=option]").nth(3).waitFor();
    await step("export", () => press(page, "Export…"));
    await page.keyboard.press("Escape");
    await step("doi", () => press(page, "Look up DOI…"));
    await step("doi-asks", async () => {
      const form = page.getByRole("form", { name: "Look up DOI…" });
      await form.getByRole("textbox").fill("10.1017/S0022112000001234");
      await page.keyboard.press("Enter");
      await page.getByRole("button", { name: "Allow lookups" }).waitFor();
    });
    await page.keyboard.press("Escape");
    await step("duplicates", () => press(page, "Duplicates 2"));
    const rows = page.locator(".entries [role=option]");
    await step("merge", async () => {
      await rows.first().click();
      await rows.last().click({ modifiers: ["Control"] });
      await press(page, "Merge…");
    });
    await page.keyboard.press("Escape");
    await step("options", () => press(page, "Settings"));
  },
  async notations({ open, step }) {
    const page = await open({ kind: "Notations", path: await kept("notations.toml", NOTATIONS) });
    await step("list", () => page.getByRole("article").first().waitFor());
    await step("edit", () => page.getByRole("article").first().getByRole("button", { name: "Edit" }).click());
    await page.keyboard.press("Escape");
    await step("export", () => press(page, "Export…"));
  },
  async missing({ open, step }) {
    const page = await open({ kind: "Bibliography", path: "/nowhere/library.bib" });
    await step("missing", () => page.getByRole("button").first().waitFor());
  },
  async start({ open, step }) {
    const page = await open(null);
    await step("start", () => page.getByRole("button").first().waitFor());
  },
  /** The files of an entry, and what a drop of many papers says. */
  async files({ open, step }) {
    const path = await kept("library.bib", LIBRARY.replace("doi      = {10.5555/tides.1},", "doi      = {10.5555/tides.1},\n  file = {:papers/2001_Roe_Tidal_bores_in_a_narrow_channel.pdf:PDF;Heights measured every ten steps:data/runs.xlsx:Excel 2007+;:data/gone.csv:CSV},\n  url      = {https://nowhere.example/tides},"));
    const folder = dirname(path);
    for (const name of ["papers", "data"]) await mkdir(join(folder, name));
    await writeFile(join(folder, "papers/2001_Roe_Tidal_bores_in_a_narrow_channel.pdf"), pdf("doi:10.5555/tides.1"));
    await writeFile(join(folder, "data/runs.xlsx"), "numbers");
    const page = await open({ kind: "Bibliography", path });
    const rows = page.locator(".entries [role=option]");
    await step("section", async () => {
      await rows.filter({ hasText: "Tidal bores" }).first().click();
      await page.getByRole("region", { name: "Files" }).scrollIntoViewIfNeeded();
    });
    await step("links", () => press(page, "Open link"));
    await page.keyboard.press("Escape");
    await step("options", async () => {
      await press(page, "Settings");
      const box = page.getByRole("dialog", { name: "Settings" });
      await box.getByRole("checkbox", { name: "Keep in folder" }).check();
      await box.getByRole("combobox", { name: "File names" }).selectOption({ index: 1 });
    });
    await step("dropping", async () => {
      await page.getByRole("dialog", { name: "Settings" }).getByRole("button", { name: "Apply" }).click();
      await page.evaluate(() => {
        const data = new DataTransfer();
        data.items.add(new File(["x"], "paper.pdf"));
        window.dispatchEvent(new DragEvent("dragover", { dataTransfer: data, cancelable: true, clientX: 300, clientY: 300 }));
      });
    });
    await step("summary", async () => {
      await page.evaluate((files) => {
        const data = new DataTransfer();
        for (const [name, text] of files) data.items.add(new File([text], name));
        window.dispatchEvent(new DragEvent("drop", { dataTransfer: data, cancelable: true, clientX: 0, clientY: 0 }));
      }, [["1.pdf", pdf("doi:10.5555/one")], ["2.pdf", pdf("doi:10.5555/two")], ["4.pdf", "not a PDF"], ["5.pdf", pdf("no number")], ["6.pdf", pdf("doi:10.5555/tides.1")], ["minutes of the meeting.docx", "x"]]);
      await page.getByRole("status", { name: "Result" }).waitFor();
    });
    await step("rename", () => press(page, "Rename by pattern"));
    await page.keyboard.press("Escape");
  },
  /** Keys that are cited in an open document, asked about before they change. */
  async keys({ rig, open, step, view }) {
    const paper = join(await mkdtemp(join(tmpdir(), "decker-looks-")), `bores-${view}`);
    await mkdir(paper);
    await writeFile(join(paper, "document.md"), '+++\nbibliography = ["r.bib"]\n+++\n\nSee [@roe2001], @roe2001 and [@poe2002].\n');
    await writeFile(join(paper, "r.bib"), "@article{roe2001,\n  title = {Tidal bores},\n}\n@book{poe2002,\n  title = {Channels},\n}\n");
    await rig.call({ type: "Open", value: { path: paper, author: "Ana Lopes" } });
    const path = await kept("library.bib", LIBRARY.replace("Tidal Bores in a Narrow Channel", "Sand of a Bay"));
    const page = await open({ kind: "Bibliography", path });
    await page.locator(".entries [role=option]").nth(2).waitFor();
    await step("cited", async () => {
      await page.locator(".entries").focus();
      await page.keyboard.press("Control+a");
      await press(page, "Regenerate citation keys");
      await page.getByRole("dialog", { name: "Regenerate citation keys" }).getByText(/cited/).first().waitFor();
    });
  },
  /** What an assistant proposes for an entry. */
  async assistant({ rig, open, step }) {
    const path = await kept("library.bib", LIBRARY);
    const page = await open({ kind: "Bibliography", path });
    await step("mine", async () => {
      await page.getByText("Use as my library").click();
      await page.getByText("My library", { exact: true }).waitFor();
    });
    const helper = rig.assistant(dirname(path));
    await step("offered", async () => {
      await helper.ask("propose_entry", { key: "poe2002", summary: "**For you**: no bore in it. Compare [@roe2001].", fields: { publisher: "Another Press", address: "Nowhere" }, why: "Read from the first page." });
      await page.locator(".entries [role=option]").filter({ hasText: "Channels of Made-Up" }).click();
      await page.getByRole("button", { name: "Review", exact: true }).waitFor();
    });
    await step("review", () => press(page, "Review"));
    helper.stop();
  },
  /** With nothing in them: a new library, a search that finds nothing, a new file of notations. */
  async nothing({ open, step }) {
    const page = await open({ kind: "Bibliography", path: await kept("library.bib", LIBRARY) });
    await page.locator(".entries [role=option]").nth(2).waitFor();
    await step("search", () => page.getByRole("searchbox").first().fill("nothing like this"));
    await page.context().close();
    const bare = await open({ kind: "Bibliography", path: await kept("empty.bib", "") });
    await step("bibliography", () => bare.getByRole("heading", { level: 1 }).waitFor());
    await bare.context().close();
    const signs = await open({ kind: "Notations", path: await kept("notations.toml", "") });
    await step("notations", () => signs.getByRole("heading", { level: 1 }).waitFor());
  },
};

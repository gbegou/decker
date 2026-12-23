// The scenes of decker Library: what `walk.mjs` takes pictures of.

import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { LIBRARY, NOTATIONS } from "../library/e2e/samples.mjs";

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
  async notations({ open, step }) {
    const page = await open({ kind: "Notations", path: await kept("notations.toml", NOTATIONS) });
    await step("list", () => page.getByRole("article").first().waitFor());
    await step("edit", () => page.getByRole("article").first().getByRole("button", { name: "Edit" }).click());
  },
  async start({ open, step }) {
    const page = await open(null);
    await step("start", () => page.getByRole("button").first().waitFor());
  },
};

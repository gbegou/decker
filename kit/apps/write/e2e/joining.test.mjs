// A co-author joins a shared document from the start screen: their copy is proposed under the document's own
// name, and a place where nothing was sent yet is told before anything is asked.

import assert from "node:assert/strict";
import { mkdtemp, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(async () => rig?.stop());

test("a shared document is joined under its own name, once it was sent", async () => {
  const folder = await mkdtemp(join(tmpdir(), "decker-joining-"));
  const shared = join(folder, "place");
  const { page: ana } = await rig.open('+++\ntitle = "Report on the beam"\n+++\n\nThe beam bends.\n');
  await menu(ana, "File", "toggleVersions");
  await ana.getByRole("textbox", { name: "Folder or web address" }).fill(shared);
  await ana.getByRole("button", { name: "Share", exact: true }).click();
  await ana.getByText("nothing is there until you click Send").waitFor();

  const ben = await rig.nothingOpen();
  const asked = [];
  ben.on("dialog", (dialog) => {
    asked.push(dialog.defaultValue());
    void dialog.accept(join(folder, dialog.defaultValue()));
  });
  await ben.getByRole("button", { name: "Join shared document…" }).click();
  await ben.getByRole("textbox", { name: "Folder or web address" }).fill(shared);
  const download = ben.getByRole("button", { name: "Download copy…" });
  await download.click();
  await ben.getByText(/click Send/).waitFor();
  assert.deepEqual(asked, [], "where to save it is asked only when there is something to save");

  await ana.getByRole("button", { name: "Send", exact: true }).click();
  await until(async () => (await readdir(join(shared, "refs", "heads"))).length > 0, "the document to be sent");
  await download.click();
  await until(() => ben.locator(".sheet img").count(), "the pages of the copy");
  assert.deepEqual(asked, ["Report on the beam.dkw"]);
  await ana.close();
  await ben.close();
});

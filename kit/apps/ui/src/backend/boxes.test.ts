// Where the file boxes of the system open, and what they are called.

import { expect, test } from "vitest";
import { FileBoxes, type SystemBoxes } from "./boxes";

/** Boxes that note what they are told and answer with `answers`, one after the other; and what the app keeps. */
function boxes(...answers: (string | null)[]) {
  const told: { title: string; defaultPath?: string }[] = [];
  const answer = async (options: { title: string; defaultPath?: string }) => (told.push(options), answers.shift() ?? null);
  const kept = new Map<string, string>();
  const storage = { getItem: (name: string) => kept.get(name) ?? null, setItem: (name: string, value: string) => void kept.set(name, value) };
  const system = { open: answer, save: answer } as SystemBoxes;
  return { files: new FileBoxes(system, storage), again: () => new FileBoxes(system, storage), told };
}

test("a box opens on the folder of the document the window shows", async () => {
  const { files, told } = boxes(null, null, null);
  files.shows("/home/ana/gate/Talk.dks");
  await files.save("Save as", "Talk.dks");
  await files.open({ title: "Open presentation" });
  files.shows("C:\\Cours\\Houle.dkw");
  await files.save("Save as", "Houle.dkw");
  expect(told.map(({ defaultPath }) => defaultPath)).toEqual(["/home/ana/gate/Talk.dks", "/home/ana/gate", "C:\\Cours\\Houle.dkw"]);
  expect(told[0]?.title).toBe("Save as");
});

test("with no document, a box opens on the folder used last, in another window too", async () => {
  const { files, again, told } = boxes("/home/ana/gate/Talk.dks", null);
  await files.save("New presentation", "Untitled.dks");
  expect(told[0]?.defaultPath).toBe("Untitled.dks");
  await again().save("New presentation", "Untitled.dks");
  expect(told[1]?.defaultPath).toBe("/home/ana/gate/Untitled.dks");
});

test("pictures are looked for where the last one was, and exports still go beside the document", async () => {
  const { files, told } = boxes("/home/ana/Pictures/wave.png", null, null);
  files.shows("/home/ana/gate/Note.dkw");
  await files.open({ title: "Choose picture" });
  await files.open({ title: "Choose picture" });
  await files.save("Export as PDF", "Note.pdf");
  expect(told.map(({ defaultPath }) => defaultPath)).toEqual(["/home/ana/gate", "/home/ana/Pictures", "/home/ana/gate/Note.pdf"]);
});

test("an export gets the ending of its format, and a folder gets none", async () => {
  const { files, told } = boxes("/home/ana/Note", "/home/ana/slides");
  expect(await files.saveExport("Talk.pdf")).toBe("/home/ana/Note.pdf");
  expect(await files.saveExport("slides", "Choose where")).toBe("/home/ana/slides");
  expect(told.map(({ title }) => title)).toEqual(["Export as PDF", "Choose where"]);
});

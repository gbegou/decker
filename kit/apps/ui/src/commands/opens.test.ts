// Every command with a shortcut that asks something says so (`opens`), so that what is typed right after
// its shortcut goes in what it opens (`document/order.ts`). Read in the source of the two editors: their
// registries need a session.

/// <reference types="vite/client" />
import { expect, test } from "vitest";
import { say } from "../words/words";
import type { CommandId } from "./registry";

const FILES: Record<string, string> = import.meta.glob(["../../../{write,stage}/src/*ommands.ts", "./format.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Those that ask in a window of the system. */
const ELSEWHERE = ["open", "openPresentation", "saveAs", "newDocument", "newPresentation"];

/** Each command written in a file with its shortcut: its id, and all that is said of it. */
function commandsIn(source: string): { id: CommandId; said: string }[] {
  const parts = source.split(/(?=\bid: ")/).slice(1);
  return parts.filter((said) => said.includes("shortcut: ")).map((said) => ({ id: /^id: "(\w+)"/.exec(said)![1] as CommandId, said }));
}

/** The commands with a shortcut of the two editors, that do not say what they open. */
const silent = () => Object.values(FILES).flatMap(commandsIn).filter(({ said }) => !said.includes("opens: "));

test("a command with a shortcut that asks something says that it opens it", () => {
  const all = Object.values(FILES).flatMap(commandsIn).map(({ id }) => id);
  expect(all.filter((id) => say(id).endsWith("…"))).toEqual(expect.arrayContaining(["link", "find", "addComment"]));
  expect(silent().filter(({ id }) => say(id).endsWith("…") && !ELSEWHERE.includes(id)).map(({ id }) => id)).toEqual([]);
});

/** What only changes the document, or a view of it: nothing opens that takes the keyboard. */
const CHANGES = /run: (\(\) => )?(void )?(document|presentation|drawing|change|last|insert)\b/;

/**
 * The commands that do something else to their window without a name that ends with "…", looked at one by one:
 * a question may open without its command saying so (that of Close). Each has why it does not say `opens`.
 */
const LOOKED_AT: Partial<Record<CommandId, string>> = {
  closeFile: "says it itself (`Leaving`): it asks only about unsaved changes",
  quit: "says it itself (`Closing.quit`)",
  presentTalk: "says it itself: Talk opens, or the slides show here",
  presentTalkHere: "as presentTalk",
  nextMisspelt: "in Write it says it itself (`gotoMisspelt`), in Stage it selects",
  previousMisspelt: "as nextMisspelt",
  insertCitation: "its list is in the text, where the keyboard stays",
  newSlide: "`before` gives the keyboard to what opens",
  copyStyle: "changes nothing one sees",
  pasteStyle: "changes the presentation",
  selectAllElements: "selects",
  undo: "changes the document",
  zoomIn: "a view",
  zoomOut: "a view",
  zoomReset: "a view",
  toggleSource: "a pane beside the text, where the keyboard stays",
  toggleSlideSource: "as toggleSource",
  closeDrawing: "saves without asking",
};

test("a command with a shortcut that acts on its window says what it opens, or was looked at", () => {
  const acting = silent().filter(({ id, said }) => !ELSEWHERE.includes(id) && !CHANGES.test(said));
  expect(acting.filter(({ id }) => !(id in LOOKED_AT)).map(({ id }) => id)).toEqual([]);
  expect(Object.keys(LOOKED_AT).filter((id) => !acting.some((one) => one.id === id)), "looked at for nothing").toEqual([]);
});

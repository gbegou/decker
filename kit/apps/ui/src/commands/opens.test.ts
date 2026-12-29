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

test("a command with a shortcut that asks something says that it opens it", () => {
  const all = Object.values(FILES).flatMap(commandsIn);
  const asking = all.filter(({ id }) => say(id).endsWith("…") && !ELSEWHERE.includes(id));
  expect(asking.map(({ id }) => id)).toEqual(expect.arrayContaining(["link", "find", "addComment"]));
  expect(asking.filter(({ said }) => !said.includes("opens: ")).map(({ id }) => id)).toEqual([]);
});

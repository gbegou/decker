// The plain helpers of the macros front end: how a macro's end is worded, and which
// words of a name a new macro's file may keep. No state here, so they are easy to test.

import type { MacroEnd } from "../wire/MacroEnd";
import { say, told } from "../words/words";

/**
 * The file name a new macro gets from the name the person typed: letters, digits and
 * underscores only, since the file must also be something Python can show in a trace.
 * Empty when nothing usable is left.
 */
export function macroFileName(name: string): string {
  const words = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  return words;
}

/**
 * The line a failure message starts with: where in the macro it went wrong, when the
 * host knows, so the person can find it in the file.
 */
export function failureTitle(end: MacroEnd): string {
  const first = end.message.split("\n")[0] ?? "";
  return end.line === null ? told(first) : say("macros.atLine", { what: told(first), line: end.line });
}

/**
 * Splits printed output into the lines to show, dropping the one empty line the end of
 * the last print leaves.
 */
export function outputLines(text: string): string[] {
  const lines = text.split("\n");
  if (lines.length > 1 && lines[lines.length - 1] === "") lines.pop();
  return lines;
}

// The lines a window adds to the log.
//
// A window that fails without a word cannot be helped from afar. So all that goes wrong in a
// window, and in debug mode all that it does, is a line of the log of decker (the folder `logs`
// of its settings folder; decker-host's `diagnosis/journal.rs` writes it). This file is the
// window's end of it: `note` adds a line, `report` adds one about something that went wrong.
//
// The lines are sent together a few times a second, by a call that waits for no other; a
// problem is sent at once. The last ones are also kept here, for the diagnostics of a window
// whose program does not answer.
//
// No line may hold the text of the document (`shape.ts` describes a call without it). As a
// second guard, the program hides what is between quotes in every line it is given.

import type { Backend } from "../backend/backend";
import type { LineLevel } from "../wire/LineLevel";
import type { WindowLine } from "../wire/WindowLine";

/** How many of the last lines a window keeps in memory. */
const KEPT = 200;

/** How many lines wait at most to be sent: past it, the oldest are lost, and counted. */
const WAITING = 2000;

/** How long lines wait before they are sent, in milliseconds. */
const DELAY = 200;

/** What is written now: set by `diagnosis.svelte.ts` from what the program says. */
export const mode = {
  /** Whether the debug mode is on: `note` keeps details only then. */
  debug: false,
  /** Whether the text of the document may be written (`DECKER_DEBUG=text`). */
  text: false,
};

/** The last lines, the oldest first, each with its time and level. */
const kept: string[] = [];

/** The lines that wait to be sent. */
let waiting: WindowLine[] = [];

/** How many lines were lost: too many at once, or a program that did not take them. */
let lost = 0;

/** The program the lines go to, and the name of this window; `null` before `logTo`. */
let sink: { backend: Backend; window: string } | null = null;

/** Set while a sending is planned. */
let planned: ReturnType<typeof setTimeout> | undefined;

/** The console as it was, before `watchPage` heard it. */
const console_ = { error: console.error.bind(console), warn: console.warn.bind(console) };

/** Sends the lines of this window to the program from now on; `window` names it in the log. */
export function logTo(backend: Backend, window: string): void {
  sink = { backend, window };
  void flush();
}

/** Adds a line. A detail (`Debug`, `Trace`) counts in debug mode only. */
export function note(level: LineLevel, module: string, message: string): void {
  if (!mode.debug && (level === "Debug" || level === "Trace")) return;
  const now = new Date();
  kept.push(`${now.toISOString()} ${level.toUpperCase()} ${module}: ${message}`);
  if (kept.length > KEPT) kept.shift();
  waiting.push({ at: now.getTime(), level, module, message });
  if (waiting.length > WAITING) {
    waiting.shift();
    lost += 1;
  }
  if (level === "Error" || level === "Warn") void flush();
  else planned ??= setTimeout(() => void flush(), DELAY);
}

/** Adds a line about something that went wrong, and says it on the console. */
export function report(module: string, problem: string): void {
  console_.warn(`decker: ${module}: ${problem}`);
  note("Error", module, problem);
}

/** Sends the lines that wait. */
export async function flush(): Promise<void> {
  clearTimeout(planned);
  planned = undefined;
  if (!sink || waiting.length === 0) return;
  const lines = waiting;
  waiting = [];
  try {
    await sink.backend.call({ type: "Diagnosis", value: { type: "Log", value: { window: sink.window, lines } } });
  } catch {
    // A problem with the log itself is not logged: that would never end. It is counted.
    lost += lines.length;
  }
}

/** The last lines of this window, the oldest first. */
export function lastLines(): readonly string[] {
  return kept;
}

/** How many lines did not reach the log. */
export function lostLines(): number {
  return lost;
}

/** The words of an error, whatever was thrown. */
export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** An error with the place it comes from: its message, then the functions that led there. */
function told(error: unknown): string {
  return error instanceof Error && error.stack ? `${error.name}: ${error.message}\n${error.stack}` : messageOf(error);
}

/** How a refusal by the page's content security policy begins: the smoke tests look for it in the log. */
const REFUSED = "refused by the policy of the page";

/** Reports what goes wrong in a page without being caught: errors thrown, promises rejected, what is said on the console. */
export function watchPage(page: Window): void {
  page.addEventListener("error", (event) => {
    report("page", `error at ${event.filename}:${event.lineno}:${event.colno}: ${told(event.error ?? event.message)}`);
  });
  page.addEventListener("unhandledrejection", (event) => report("page", `nobody handled: ${told(event.reason)}`));
  // What the page may load and run is in tauri.conf.json (`security.csp`): a refusal is a fault of ours, or a document's trick.
  page.document.addEventListener("securitypolicyviolation", ({ effectiveDirective, blockedURI }) => {
    report("page", `${REFUSED}: ${effectiveDirective} ${blockedURI.slice(0, 200)}`);
  });
  page.addEventListener("pagehide", () => void flush());
  // The libraries (Svelte among them) say their errors on the console.
  console.error = (...said: unknown[]) => {
    console_.error(...said);
    note("Error", "console", said.map(told).join(" "));
  };
  console.warn = (...said: unknown[]) => {
    console_.warn(...said);
    note("Warn", "console", said.map(told).join(" "));
  };
}

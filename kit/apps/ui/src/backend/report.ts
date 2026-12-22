// What goes wrong in a window, kept so that the person sees it and can send it back.
//
// A window that fails without a word cannot be helped from afar. So every problem a window
// meets (a call to the Rust side that could not be made or was refused, an error thrown in
// the page) is `report`ed: kept here among the last ones, and handed to the Rust side,
// which writes it to the log file in decker's config folder (`logs/decker.log`; see
// decker-host's `report.rs`). The window shows the problem as well (the status bar says
// what was refused).
//
// "Copy diagnostics" (Help menu) puts on the clipboard what is needed to read a report:
// `diagnosticsText` gathers the facts of the Rust side (version, system, toolchain, where
// the files are, its last problems), those of the page (its web view, whether it has the
// keyboard, how many keys it saw and how many edits it sent), and the last problems.

import type { About } from "../wire/About";
import type { Call } from "../wire/Call";
import type { Backend } from "./backend";

/** How many of the last problems a window keeps. */
const KEPT = 30;

/** The last problems of this window, the oldest first, each with its time. */
const problems: string[] = [];

/** Where problems go besides memory: the Rust side's log, once `reportTo` has a backend. */
let sink: ((problem: string) => void) | null = null;

/**
 * What the keyboard and the edits did in this window since it opened. A count that stays
 * at 0 says where typing stops: no key reached the page (it does not have the keyboard),
 * keys came but no edit was sent, or edits were sent and failed.
 */
export const seen = {
  /** Keys pressed in the field that takes the keys of the document. */
  keys: 0,
  /** Texts typed there (each `input` event of the field). */
  typed: 0,
  /** Characters composed by an input method (dead keys, accents on some keyboards). */
  composed: 0,
  /** Edits sent to the session (`Input` calls). */
  edits: 0,
  /** Edits the session refused or that could not be sent. */
  failedEdits: 0,
};

/** Sends the problems of this window to the Rust side's log from now on. */
export function reportTo(backend: Backend): void {
  // A problem with the log itself is not reported again: that would never end.
  sink = (problem) => void backend.call({ type: "Log", value: { problem } }).catch(() => {});
}

/** Keeps a problem, says it on the console, and hands it to the log. */
export function report(problem: string): void {
  problems.push(`${new Date().toISOString()} ${problem}`);
  if (problems.length > KEPT) problems.shift();
  console.warn(`decker: ${problem}`);
  sink?.(problem);
}

/** The last problems of this window, the oldest first. */
export function recentProblems(): readonly string[] {
  return problems;
}

/** The words of an error, whatever was thrown. */
export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Reports what goes wrong in a page without being caught: errors thrown, promises rejected. */
export function watchPage(page: Window): void {
  // The smoke tests read the counts from the page when typing fails (`window.deckerSeen`).
  Object.assign(page, { deckerSeen: seen });
  page.addEventListener("error", (event) => report(`error in the page: ${event.message}`));
  page.addEventListener("unhandledrejection", (event) => report(`error in the page: ${messageOf(event.reason)}`));
}

/** What the page knows of itself, for the diagnostics: see `pageFacts`. */
export interface PageFacts {
  /** The app: "decker Write". */
  app: string;
  /** The web view's own description: names WebView2 ("Edg/…") or WebKit, and its version. */
  userAgent: string;
  /** The language of the system, as the page sees it. */
  language: string;
  /** Whether the page has the keyboard of the system (`document.hasFocus()`). */
  focused: boolean;
  /** What in the page has the keyboard: a tag and its class. */
  active: string;
  /** Screen pixels per CSS pixel: the scaling of the screen. */
  pixelRatio: number;
  /** What is said of the open document, line by line; empty when none is open. */
  document: string[];
}

/** The facts of the page this runs in; `document` lines are given by the caller. */
export function pageFacts(app: string, documentLines: string[] = []): PageFacts {
  const active = document.activeElement;
  return {
    app,
    userAgent: navigator.userAgent,
    language: navigator.language,
    focused: document.hasFocus(),
    active: active ? `${active.tagName.toLowerCase()}${active.className ? `.${String(active.className).split(" ")[0]}` : ""}` : "none",
    pixelRatio: window.devicePixelRatio,
    document: documentLines,
  };
}

/**
 * The text "Copy diagnostics" puts on the clipboard: plain lines a person can paste in a
 * mail or a message. `about` is `null` when the Rust side could not be asked (then that
 * failure is among the problems).
 */
export function diagnosticsText(about: About | null, page: PageFacts, windowProblems: readonly string[]): string {
  const lines = [`decker diagnostics: ${page.app}`];
  if (about) {
    lines.push(
      `version: ${about.version} (${about.program})`,
      `system: ${about.os} ${about.arch}${about.toolchain ? `, built with the ${about.toolchain} toolchain` : ""}`,
      `config folder: ${about.config_folder ?? "none"}`,
      `log file: ${about.log_file ?? "none"}`,
      `working folders: ${about.working_folders}`,
    );
  } else {
    lines.push("the program could not be asked for its version");
  }
  lines.push(
    `web view: ${page.userAgent}`,
    `language: ${page.language}; screen scaling: ${page.pixelRatio}`,
    `keyboard: the page ${page.focused ? "has" : "does NOT have"} it; it is in ${page.active}`,
    `seen: ${seen.keys} keys, ${seen.typed} texts typed, ${seen.composed} composed; ${seen.edits} edits sent, ${seen.failedEdits} failed`,
  );
  if (page.document.length > 0) lines.push("document:", ...page.document.map((line) => `  ${line}`));
  const all = [...(about?.problems ?? []).map((problem) => `  (program) ${problem}`), ...windowProblems.map((problem) => `  (window) ${problem}`)];
  lines.push(all.length > 0 ? "last problems:" : "last problems: none", ...all);
  return lines.join("\n");
}

/**
 * Gathers the diagnostics and puts them on the clipboard; gives the text, so that the window
 * can also show it (a clipboard may refuse).
 */
export async function copyDiagnostics(backend: Backend, page: PageFacts): Promise<string> {
  let about: About | null = null;
  try {
    const reply = await backend.call({ type: "About" });
    if (reply.type === "About") about = reply.value;
    else report(`About: unexpected answer ${reply.type}`);
  } catch (error) {
    report(`About: ${messageOf(error)}`);
  }
  const text = diagnosticsText(about, page, recentProblems());
  await backend.copy(text).catch((error: unknown) => report(`the clipboard refused the diagnostics: ${messageOf(error)}`));
  return text;
}

/** What the diagnostics say of an open document or presentation: no text of it, only its state. */
export interface DocumentState {
  path: string;
  folder: string;
  pages: readonly unknown[];
  revision: number;
  modified: boolean;
  refused: string | null;
  diagnostics: readonly { message: string }[];
}

/** The lines the diagnostics give an open document (see `PageFacts.document`). */
export function documentLines(open: DocumentState): string[] {
  const lines = [
    `path: ${open.path}`,
    `working folder: ${open.folder}`,
    `pages: ${open.pages.length}; revision: ${open.revision}; ${open.modified ? "not saved" : "saved"}`,
  ];
  if (open.refused) lines.push(`refused: ${open.refused}`);
  // What the typesetter said, the most serious first: a page that does not change shows here.
  for (const diagnostic of open.diagnostics.slice(0, 5)) lines.push(`typesetting: ${diagnostic.message}`);
  return lines;
}

/**
 * Whether a call is one of the report's own (About, Log). The desktop backends send these
 * at once, not behind the calls in order (see ordered.ts): "Copy diagnostics" must answer
 * even when a call before it never does.
 */
export function isReportCall(call: Call): boolean {
  return call.type === "About" || call.type === "Log";
}

/** How long a call may take before it is reported as slow (see `inOrder`): ten seconds. */
export const SLOW_CALL = {
  after: 10_000,
  tell: (call: Call) => report(`${call.type} has not answered after 10 s: the calls after it wait for it`),
};

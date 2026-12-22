// What "Copy diagnostics" says, and how a window's problems are kept and handed to the log.

import { expect, test } from "vitest";
import type { About } from "../wire/About";
import type { Backend } from "./backend";
import { copyDiagnostics, diagnosticsText, documentLines, recentProblems, report, reportTo, seen, type PageFacts } from "./report";

const about: About = {
  version: "0.1.0",
  program: "decker-write",
  os: "windows",
  arch: "x86_64",
  toolchain: "gnu",
  config_folder: "C:\\Users\\Ana\\AppData\\Roaming\\decker",
  log_file: "C:\\Users\\Ana\\AppData\\Roaming\\decker\\logs\\decker.log",
  working_folders: "C:\\Users\\Ana\\AppData\\Local\\decker\\open",
  problems: ["2026-12-22T10:00:00Z decker-write: Input: no such session"],
};

const page: PageFacts = {
  app: "decker Write",
  userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/131.0.0.0",
  language: "fr-FR",
  focused: false,
  active: "textarea.field",
  pixelRatio: 1.25,
  document: ["path: C:\\Thèse\\Mon essai.dkw"],
};

test("the diagnostics name the system, the toolchain, the keyboard and the last problems", () => {
  const text = diagnosticsText(about, page, ["2026-12-22T10:00:01.000Z Save: the disk is full"]);
  expect(text).toContain("system: windows x86_64, built with the gnu toolchain");
  expect(text).toContain("log file: C:\\Users\\Ana\\AppData\\Roaming\\decker\\logs\\decker.log");
  expect(text).toContain("web view: Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/131.0.0.0");
  // The fact that matters most when typing reaches nothing.
  expect(text).toContain("keyboard: the page does NOT have it; it is in textarea.field");
  expect(text).toContain("  path: C:\\Thèse\\Mon essai.dkw");
  expect(text).toContain("  (program) 2026-12-22T10:00:00Z decker-write: Input: no such session");
  expect(text).toContain("  (window) 2026-12-22T10:00:01.000Z Save: the disk is full");
});

test("without an answer from the program, the diagnostics still say what the page knows", () => {
  const text = diagnosticsText(null, { ...page, focused: true }, []);
  expect(text).toContain("the program could not be asked for its version");
  expect(text).toContain("keyboard: the page has it");
  expect(text).toContain("last problems: none");
});

test("a document is described by its state, with what the typesetter said", () => {
  const lines = documentLines({
    path: "/home/ana/Thèse.dkw",
    folder: "/home/ana/.local/share/decker/open/1/Thèse",
    pages: [undefined, undefined],
    revision: 7,
    modified: true,
    refused: "Nothing to undo",
    diagnostics: [{ message: "unknown font" }],
  });
  expect(lines).toEqual([
    "path: /home/ana/Thèse.dkw",
    "working folder: /home/ana/.local/share/decker/open/1/Thèse",
    "pages: 2; revision: 7; not saved",
    "refused: Nothing to undo",
    "typesetting: unknown font",
  ]);
});

/** A backend that answers About and keeps what is logged and copied; the rest is not used. */
function fakeBackend(logged: string[], copied: string[], answer = true): Backend {
  return {
    call: async (call: { type: string; value?: { problem?: string } }) => {
      if (call.type === "Log") logged.push(call.value?.problem ?? "");
      if (call.type === "About") {
        if (!answer) throw new Error("the program is gone");
        return { type: "About", value: about };
      }
      return { type: "Done" };
    },
    copy: async (text: string) => void copied.push(text),
  } as unknown as Backend;
}

test("a problem is kept, and handed to the program's log", () => {
  const logged: string[] = [];
  reportTo(fakeBackend(logged, []));
  report("Input: the session is gone");
  expect(logged).toEqual(["Input: the session is gone"]);
  expect(recentProblems().at(-1)).toMatch(/Z Input: the session is gone$/);
});

test("copying the diagnostics puts them on the clipboard, even when the program does not answer", async () => {
  const copied: string[] = [];
  seen.keys = 12;
  const text = await copyDiagnostics(fakeBackend([], copied, false), page);
  expect(copied).toEqual([text]);
  expect(text).toContain("seen: 12 keys");
  expect(text).toContain("About: the program is gone");
});

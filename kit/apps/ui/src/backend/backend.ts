// The way a window talks to the Rust side.
//
// A window asks with a *call* and gets a *reply*; a session also tells the window
// things on its own (new pages, where the caret is): those are *pushes*. The types of
// all three are generated from the Rust types (see ../wire).
//
// There are two backends: inside an app, the calls go through Tauri (each app has its
// own small file for it); in a plain browser, used to develop and to test the front
// end, they go through a web socket to `decker serve` (see ./socket.ts). The rest of
// the front end only knows this interface, so it does not care which one it has.

import type { HandedFiles } from "./handed";
import type { Call } from "../wire/Call";
import type { LibraryKind } from "../wire/LibraryKind";
import type { Push } from "../wire/Push";
import type { Reply } from "../wire/Reply";

/** Something that wants to hear the pushes. */
export type Listener = (push: Push) => void;

export interface Backend {
  /** Asks the Rust side something and waits for its answer. */
  call(call: Call): Promise<Reply>;

  /**
   * Registers a function that gets every push. Returns a function that stops it.
   */
  listen(listener: Listener): () => void;

  /**
   * The document the app was started for, if any: the person opened a document from
   * the file manager, or named one on the command line.
   */
  startDocument(): Promise<string | null>;

  /**
   * The window shows the file at this path, or nothing (`null`): the file boxes open on its folder. A browser has none.
   */
  shows?(path: string | null): void;

  /**
   * Asks the person which document to open: a `.dkw` or `.dks` file, or the file of
   * the text inside a folder. Gives its path, or `null` when they change their mind.
   * `title` is that of the box, when the document is not for the window to open.
   */
  chooseDocument(title?: string): Promise<string | null>;

  /**
   * Asks the person which folder to open as a document or a presentation ("Open
   * folder…"). A native box cannot offer files and folders together on every system, so
   * this is a box of its own. `null` when they change their mind.
   */
  chooseFolder(): Promise<string | null>;

  /**
   * Asks the person which file of another format to import (LaTeX, pandoc Markdown,
   * Typst, Word). Gives its path, or `null` when they change their mind.
   */
  chooseImport(): Promise<string | null>;

  /**
   * Asks the person for a Word file a co-author sent back. Gives its path, or `null`
   * when they change their mind.
   */
  chooseWordFile(): Promise<string | null>;

  /** Puts a text on the clipboard of the system. */
  copy(text: string): Promise<void>;

  /** The text the clipboard of the system holds; empty when it holds none. */
  pasted(): Promise<string>;

  /**
   * The picture the clipboard of the system holds, `null` when it holds none. A
   * backend without it pastes no pictures.
   */
  pastedPicture?(): Promise<Blob | null>;

  /**
   * Puts a text and its HTML on the clipboard of the system together, so that a program
   * that reads HTML (Word, a mail, a browser) keeps the headings, lists and tables, and
   * one that reads text gets `text`. A backend without it puts the text only.
   */
  copyRich?(text: string, html: string): Promise<void>;

  /**
   * Everything the clipboard of the system holds that decker reads: its text, its HTML and
   * a picture. A backend without it gives the text only (`pasted`).
   */
  pastedRich?(): Promise<ClipboardContents>;

  /**
   * Asks the person for one of their library files: the `.bib` library or the notations
   * file. Gives its path, or `null` when they change their mind. A backend without it
   * cannot choose a library.
   */
  chooseLibrary?(kind: LibraryKind): Promise<string | null>;

  /**
   * Asks the person where to make a new document or presentation: a file, proposed as
   * `Untitled.dkw` (`.dks`), whose ending is added when the person typed none; or `name`, without an ending. `null` when
   * they change their mind. `title` is that of the box, when it is not for a new one ("Save as").
   */
  chooseNewDocument(name?: string, title?: string): Promise<string | null>;

  /**
   * Asks the person where to make a copy as a folder ("Save as a folder…"): the name
   * the person gives is that of the folder, which decker makes; no ending is added. `name` is
   * proposed. `null` when they change their mind.
   */
  chooseNewFolder(name?: string): Promise<string | null>;

  /**
   * Asks the person for a picture to put in a figure. Gives its path, or `null` when
   * they change their mind.
   */
  choosePicture(): Promise<string | null>;

  /**
   * Asks the person for a video or an animated picture to put on a slide. Gives its path,
   * or `null` when they change their mind. Only the windows of slides offer it.
   */
  chooseVideo?(): Promise<string | null>;

  /**
   * Asks the person for the program of a Python, in a file box, and gives its path; `null` when they change their
   * mind. The windows that run macros offer it.
   */
  choosePython?(): Promise<string | null>;

  /**
   * Asks the person for another presentation to take slides or layouts from: a `.dks` file,
   * a file of layouts (`.dkl`), a PowerPoint file, or the file of the text inside a folder.
   * `null` when they change their mind. Only decker Stage offers it.
   */
  choosePresentation?(): Promise<string | null>;

  /**
   * Asks the person where to write an export, proposing a name. A name that ends as a file
   * of a known format does (`Thèse.pdf`, `.docx`, `.pptx`) gets that format's filter, and its
   * ending is added when the person typed none; any other name is that of a folder, which
   * decker makes. `null` when they change their mind. `title` is that of the box, when what
   * is written is no export.
   */
  chooseTarget(proposed: string, title?: string): Promise<string | null>;

  /**
   * Opens a web or mail address (the address of a link) in the browser or the mail
   * program. A backend without it opens no links.
   */
  openAddress?(address: string): Promise<void>;

  /**
   * Opens what was just exported, a file with the person's program for it or a folder; with `show`,
   * shows it in its folder. Throws a sentence for the person when it cannot.
   */
  openExported(path: string, show: boolean): Promise<void>;

  /**
   * Has the window ask before it closes: `ask` says whether it may, once the person has answered.
   * Returns a function that stops it. Only the windows of the app offer it: in a browser, the
   * browser asks by itself.
   */
  onCloseAsked?(ask: () => Promise<boolean>): () => void;

  /** Quits the app, after the windows that hold unsaved work have asked. A browser cannot. */
  quit?(): Promise<boolean>;

  /**
   * The files the system hands over while the app runs (a double-click on a Mac): see
   * `./handed.ts`. A browser has none.
   */
  handed?: HandedFiles;
}

/** A reply that says the call failed, as an error to throw. */
/** What the clipboard of the system holds, in the forms decker reads; empty where it has none. */
export interface ClipboardContents {
  /** Its text. */
  text: string;
  /** Its HTML: what Word and browsers put there beside the text. */
  html: string;
  /** A picture (PNG or JPEG). */
  picture: Blob | null;
}

export class CallFailed extends Error {}

/**
 * Makes a call whose only good answer is "done", and throws what the Rust side
 * says otherwise.
 */
export async function done(backend: Backend, call: Call): Promise<void> {
  const reply = await backend.call(call);
  if (reply.type === "Failed") throw new CallFailed(reply.value);
}

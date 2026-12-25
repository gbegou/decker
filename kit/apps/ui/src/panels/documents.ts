// The windows of the chapters of a document, each open alone, wherever the app runs.
//
// Inside the app they are windows of the same program, made by the Rust side
// (kit/crates/decker/src/apps/documents.rs); in a browser (development, tests) each is a second
// page of the app, with the path of the chapter in its address.

import { popupFeatures } from "./windows";

/** What a window asks of where it runs, to show another part of the document. */
export interface DocumentWindows {
  /** Shows a chapter in a window of its own: the one that has it, or a new one. */
  open(path: string): Promise<void>;
  /** Brings the window that shows a document to the front. Says whether there is one. */
  show(path: string): Promise<boolean>;
  /** Closes the window that asks: a chapter's, once the chapter is closed. */
  closeThis(): Promise<void>;
}

/** The address of the page of a chapter, from that of the page that opens it. */
export function chapterAddress(search: string, page: string, path: string): string {
  const query = new URLSearchParams(search);
  query.set("alone", "1");
  query.set("open", path);
  return `${page}?${query}`;
}

/** Whether a page is the window of a chapter, from its address. */
export const isAlone = (search: string): boolean => new URLSearchParams(search).get("alone") !== null;

/** Such windows in a browser. */
export class BrowserDocumentWindows implements DocumentWindows {
  /** The pages opened, by the path of what they show. */
  private readonly opened = new Map<string, WindowProxy>();

  open(path: string): Promise<void> {
    const known = this.opened.get(path);
    if (known && !known.closed) known.focus();
    else {
      const page = window.open(chapterAddress(location.search, location.pathname, path), "_blank", popupFeatures(null));
      if (page) this.opened.set(path, page);
    }
    return Promise.resolve();
  }

  show(): Promise<boolean> {
    // A page can only reach the one that opened it: that of the whole document.
    const opener = window.opener as WindowProxy | null;
    if (!opener || opener.closed) return Promise.resolve(false);
    opener.focus();
    return Promise.resolve(true);
  }

  closeThis(): Promise<void> {
    // A browser refuses it to a page the person opened: the start screen stays.
    window.close();
    return Promise.resolve();
  }
}

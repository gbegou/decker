// What a window of decker Library asks of where it runs, beyond what every app does: which
// library it is for, another window, the files dropped on it.
//
// Inside the app these are windows of the system (tauri.ts); in a plain browser (development,
// tests) they are pages, whose address says what to show: `?kind=Bibliography&path=/a/b.bib`.

import type { Backend } from "$ui/backend/backend";
import { askPath, fileFilter } from "$ui/backend/files";
import { SocketBackend } from "$ui/backend/socket";
import type { LibraryKind } from "$ui/wire/LibraryKind";
import { ALL_KINDS, KINDS, newPath } from "$ui/library/kinds";
import { TauriBackend } from "./tauri";
import { say } from "$ui/words/words";

/** What a window is asked to show. */
export interface Asked {
  kind: LibraryKind;
  /** The file; `null` for the person's own library. */
  path: string | null;
  /** The document that asks: "Cite" goes to it. */
  from: string | null;
}

/** A file dropped on the window: its path, or in a browser the file itself. */
export type Dropped = string | File;

/** A place in the window, in the pixels of the page. */
export interface Point {
  x: number;
  y: number;
}

export interface LibraryBackend extends Backend {
  /** What this window is for; `null` when the person chooses. */
  asked(): Promise<Asked | null>;
  /** Says which file this window shows, once it is chosen. */
  showing(kind: LibraryKind, path: string): void;
  /** Hears when a document asks for this window, which is open already. */
  onAsked(listener: (from: string | null) => void): () => void;
  /** Hears the files dropped and where, and where some are held over the window (`null`: no more). */
  onDrop(listener: (files: Dropped[], at: Point) => void, over: (at: Point | null) => void): () => void;
  /** Asks the person for PDF, `.bib` and `.ris` files to add. */
  choosePapers(): Promise<string[]>;
  /** Asks the person for files of any kind, to attach. */
  chooseFiles(): Promise<string[]>;
  /** Asks the person for pictures to add. */
  choosePictures(): Promise<string[]>;
  /** Asks the person for one file of any kind. */
  chooseFile(): Promise<string | null>;
  /** Asks the person where to make a new library. */
  chooseNewLibrary(kind: LibraryKind): Promise<string | null>;
  /** Asks the person for a library of any kind. */
  chooseAnyLibrary(): Promise<string | null>;
  /** Asks for a document or a presentation, to know what it cites. */
  chooseCiting(): Promise<string | null>;
  /** Shows a library in the window it has, or in a new one; `path` is `null` for the person's own. */
  showLibrary(kind: LibraryKind, path: string | null): Promise<void>;
  /** Closes this window. */
  closeSelf(): void;
}

/** The backend of a page. */
class BrowserBackend extends SocketBackend implements LibraryBackend {
  async asked(): Promise<Asked | null> {
    const query = new URLSearchParams(location.search);
    const kind = ALL_KINDS.find((one) => one === query.get("kind"));
    if (!kind) return null;
    return { kind, path: query.get("path"), from: query.get("from") };
  }

  showing(kind: LibraryKind, path: string): void {
    // The address says what the page shows, whatever way it came to it: whoever opens pages (the trials) finds it by that.
    const url = new URL(location.href);
    url.searchParams.set("kind", kind);
    url.searchParams.set("path", path);
    history.replaceState(null, "", url);
  }

  onAsked(listener: (from: string | null) => void): () => void {
    const hear = (event: Event): void => listener((event as CustomEvent<string | null>).detail);
    window.addEventListener("decker-asked", hear);
    return () => window.removeEventListener("decker-asked", hear);
  }

  onDrop(listener: (files: Dropped[], at: Point) => void, over: (at: Point | null) => void): () => void {
    const held = (event: DragEvent): void => {
      event.preventDefault();
      over({ x: event.clientX, y: event.clientY });
    };
    const left = (event: DragEvent): void => {
      if (event.relatedTarget === null) over(null);
    };
    const dropped = (event: DragEvent): void => {
      event.preventDefault();
      over(null);
      listener([...(event.dataTransfer?.files ?? [])], { x: event.clientX, y: event.clientY });
    };
    window.addEventListener("dragover", held);
    window.addEventListener("dragleave", left);
    window.addEventListener("drop", dropped);
    return () => {
      window.removeEventListener("dragover", held);
      window.removeEventListener("dragleave", left);
      window.removeEventListener("drop", dropped);
    };
  }

  async choosePapers(): Promise<string[]> {
    const path = askPath(fileFilter("file.papers", "pdf", "bib", "ris").name);
    return path ? [path] : [];
  }

  async chooseFiles(): Promise<string[]> {
    const path = await this.chooseFile();
    return path ? [path] : [];
  }

  async choosePictures(): Promise<string[]> {
    return this.chooseFiles();
  }

  async chooseFile(): Promise<string | null> {
    return askPath(say("file.any"));
  }

  async chooseNewLibrary(kind: LibraryKind): Promise<string | null> {
    const path = askPath(say("file.libraries"), KINDS[kind].newFile);
    return path ? newPath(kind, path) : null;
  }

  async chooseAnyLibrary(): Promise<string | null> {
    return askPath(fileFilter("file.libraries", "bib", "toml").name);
  }

  async chooseCiting(): Promise<string | null> {
    return askPath(fileFilter("file.deckerFiles", "dkw", "dks").name);
  }

  async showLibrary(kind: LibraryKind, path: string | null): Promise<void> {
    const query = new URLSearchParams(location.search);
    query.set("kind", kind);
    if (path) query.set("path", path);
    else query.delete("path");
    window.open(`?${query}`);
  }

  closeSelf(): void {
    window.close();
  }
}

/** The backend of this window: the app's, or in a browser the one of `decker serve`. */
export function chooseBackend(): LibraryBackend {
  if ("__TAURI_INTERNALS__" in window) return new TauriBackend();
  const port = new URLSearchParams(location.search).get("serve") ?? "4780";
  return new BrowserBackend(`ws://127.0.0.1:${port}`);
}

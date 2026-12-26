// What a window of decker Library asks of where it runs, beyond what every app does: which
// library it is for, another window, the files dropped on it.
//
// Inside the app these are windows of the system (tauri.ts); in a plain browser (development,
// tests) they are pages, whose address says what to show: `?kind=Bibliography&path=/a/b.bib`.

import type { Backend } from "$ui/backend/backend";
import { askPath, fileFilter, withExtension } from "$ui/backend/files";
import { SocketBackend } from "$ui/backend/socket";
import type { LibraryKind } from "$ui/wire/LibraryKind";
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
  /** Asks the person for one file of any kind. */
  chooseFile(): Promise<string | null>;
  /** Asks the person where to make a new library. */
  chooseNewLibrary(kind: LibraryKind): Promise<string | null>;
  /** Asks the person for a library of either kind. */
  chooseAnyLibrary(): Promise<string | null>;
  /** Asks for a document or a presentation, to know what it cites. */
  chooseCiting(): Promise<string | null>;
  /** Shows a library in the window it has, or in a new one; `path` is `null` for the person's own. */
  showLibrary(kind: LibraryKind, path: string | null): Promise<void>;
  /** Closes this window. */
  closeSelf(): void;
}

/** The name proposed for a new library. */
export const NEW_FILE: Record<LibraryKind, string> = { Bibliography: "library.bib", Notations: "notations.toml" };

/** What a library file holds, by its ending. */
export const kindOf = (path: string): LibraryKind => (path.toLowerCase().endsWith(".toml") ? "Notations" : "Bibliography");

/** The backend of a page. */
class BrowserBackend extends SocketBackend implements LibraryBackend {
  async asked(): Promise<Asked | null> {
    const query = new URLSearchParams(location.search);
    const kind = query.get("kind");
    if (kind !== "Bibliography" && kind !== "Notations") return null;
    return { kind, path: query.get("path"), from: query.get("from") };
  }

  showing(): void {}

  onAsked(): () => void {
    return () => {};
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

  async chooseFile(): Promise<string | null> {
    return askPath(say("file.any"));
  }

  async chooseNewLibrary(kind: LibraryKind): Promise<string | null> {
    const path = askPath(say("file.libraries"), NEW_FILE[kind]);
    return path ? withExtension(path, kind === "Notations" ? "toml" : "bib") : null;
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

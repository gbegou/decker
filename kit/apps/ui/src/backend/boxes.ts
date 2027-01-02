// The boxes of the system that ask for a file or a folder: on which folder they open, and under which title.
//
// A box that is told neither opens on the folder decker was started from, under the name its toolkit gives it ("Save
// File", in English whatever the language of decker). So each is told both:
// - one that writes opens on the folder of the document the window shows;
// - one that reads does the same, but for the second time: it opens where the person found the last file of that sort;
// - with no document, both open on the folder used last, in any window of the app.

import { exportFilter, exportTitle, folderOf, withExtension, type FileFilter } from "./files";

/** What a box of the system is told. */
interface BoxOptions {
  title: string;
  /** The folder it opens on, or the file it proposes there. */
  defaultPath?: string;
  filters?: FileFilter[];
  multiple?: boolean;
  directory?: boolean;
}

/** The two boxes of the system, as Tauri's plugin gives them. */
export interface SystemBoxes {
  open(options: BoxOptions): Promise<string | string[] | null>;
  save(options: BoxOptions): Promise<string | null>;
}

/** What a box that reads is asked for. */
interface ReadOptions {
  title: string;
  filters?: FileFilter[];
  /** A folder is asked for, not a file. */
  directory?: boolean;
}

/** Where the folder used last is kept. */
const USED = "decker.folder";

/** A name in a folder, with the separator of the folder. */
const inFolder = (folder: string, name: string): string => {
  const separator = folder.includes("\\") ? "\\" : "/";
  return folder.endsWith(separator) ? `${folder}${name}` : `${folder}${separator}${name}`;
};

/** The file boxes of a window. */
export class FileBoxes {
  /** The folder of what the window shows; `null` for none. */
  private shown: string | null = null;
  /** Where the person found the last file, by the title of the box. */
  private readonly found = new Map<string, string>();

  constructor(
    private readonly system: SystemBoxes,
    private readonly storage: Pick<Storage, "getItem" | "setItem"> = localStorage,
  ) {}

  /** The window shows the file at this path, or nothing. */
  shows(path: string | null): void {
    const folder = path === null ? null : folderOf(path);
    if (folder === this.shown) return;
    this.shown = folder;
    // Another document has its files elsewhere.
    this.found.clear();
  }

  /** Asks for one file, or for a folder. */
  async open(options: ReadOptions): Promise<string | null> {
    const chosen = await this.read(options, false);
    return chosen[0] ?? null;
  }

  /** Asks for some files; gives none when the person gives up. */
  openSeveral(options: ReadOptions): Promise<string[]> {
    return this.read(options, true);
  }

  /** Asks where to write, under a proposed name. */
  async save(title: string, proposed: string, filters?: FileFilter[]): Promise<string | null> {
    const folder = this.shown ?? this.storage.getItem(USED);
    const path = await this.system.save({ title, defaultPath: folder ? inFolder(folder, proposed) : proposed, ...(filters ? { filters } : {}) });
    if (path) this.storage.setItem(USED, folderOf(path));
    return path;
  }

  /**
   * Asks where to write an export, under a proposed name. A file of a known format (PDF, Word) gets its filter and its
   * ending, which a person may have left out; a name without an ending is that of a folder.
   */
  async saveExport(proposed: string, title = exportTitle(proposed)): Promise<string | null> {
    const { filters, extension } = exportFilter(proposed);
    const path = await this.save(title, proposed, filters);
    return path && extension ? withExtension(path, extension) : path;
  }

  private async read(options: ReadOptions, multiple: boolean): Promise<string[]> {
    const folder = this.found.get(options.title) ?? this.shown ?? this.storage.getItem(USED);
    const chosen = await this.system.open({ ...options, multiple, ...(folder ? { defaultPath: folder } : {}) });
    const paths = chosen === null ? [] : [chosen].flat();
    const [first] = paths;
    if (first !== undefined) {
      this.found.set(options.title, folderOf(first));
      this.storage.setItem(USED, folderOf(first));
    }
    return paths;
  }
}

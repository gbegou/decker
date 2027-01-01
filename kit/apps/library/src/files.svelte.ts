// The files a person gives the window of a bibliography: dropped on it, chosen in a box, and later put
// in their folder. Which file goes where is said here, once: references are read, a file is attached to the entry it is
// dropped on, and a PDF dropped elsewhere, or with others, finds or makes its entry.

import { say } from "$ui/words/words";
import type { OpenLibrary } from "$ui/library/open.svelte";
import type { BibEntryRow } from "$ui/wire/BibEntryRow";
import type { FilePlan } from "$ui/wire/FilePlan";
import type { Filing } from "$ui/wire/Filing";
import type { Dropped, LibraryBackend, Point } from "./backend";
import { Batch, nameOf, type BatchResult, type Given } from "./batch.svelte";
import type { Tools } from "./tools";

/** Where files are held or dropped. */
export interface Target {
  /** The entry under them; `null` for none. */
  key: string | null;
  /** Whether they are over the list of its files, where several PDF files are attached to it too. */
  files: boolean;
}

/** What the files need of the window of the bibliography. */
interface Window {
  backend: LibraryBackend;
  library: OpenLibrary;
  tools: Tools;
  /** Adds the references of a text. */
  importText: (text: string) => Promise<void>;
  /** Shows an entry. */
  show: (key: string) => Promise<void>;
  /** Told when many were taken. */
  ontaken: (result: BatchResult) => Promise<void>;
  /** Says which entries got another key than theirs. */
  told: (pairs: [string, string][]) => Promise<void>;
}

/** The endings of the files that hold references, wherever they are dropped. */
const REFERENCES = ["bib", "ris"];
/** Those that may hold some: on an entry they are attached to it, like any file. */
const PERHAPS = ["json", "txt"];

const endingOf = (file: Dropped): string => /\.([^.]+)$/.exec(nameOf(file))?.[1]?.toLowerCase() ?? "";

/** What is under a point of the window. */
export function targetAt({ x, y }: Point): Target {
  // Outside the window, or with a point that is no number, the browser finds nothing.
  const under = document.elementFromPoint(x, y);
  return { key: under?.closest<HTMLElement>("[data-entry]")?.dataset.entry ?? null, files: under?.closest("[data-files]") != null };
}

/** The files of a window of a bibliography. */
export class Files {
  /** Where files are held; `null` when none are. */
  held: Target | null = $state.raw(null);
  /** Files about to be stored or renamed: the person is asked. */
  asked: { what: Filing; plan: FilePlan; keys: string[] } | null = $state.raw(null);
  /** What is done to many. */
  readonly batch: Batch;

  constructor(private readonly window: Window) {
    this.batch = new Batch(window.library);
  }

  /** Whether files are kept in a folder of the person's. */
  get kept(): boolean {
    return this.window.tools.options?.file_rule.kept ?? false;
  }

  /** Whether files dropped at `target` are only attached there: nothing that is typed is left for it. */
  onlyAttached(files: Dropped[], target: Target): boolean {
    return files.every((file) => this.goesTo(file, target, files) !== null);
  }

  /**
   * The entry a dropped file is attached to; `null` for one that finds its own way: references, and papers dropped
   * together, which hardly are all of the entry that happens to be under them.
   */
  private goesTo(file: Dropped, target: Target, all: Dropped[]): string | null {
    const ending = endingOf(file);
    const papers = ending === "pdf" && all.filter((one) => endingOf(one) === "pdf").length > 1;
    return REFERENCES.includes(ending) || ending === "" || (papers && !target.files) ? null : target.key;
  }

  /** Takes the files dropped or chosen. */
  async take(dropped: Dropped[], target: Target = { key: null, files: false }): Promise<void> {
    const { files, folders } = await this.expanded(dropped);
    const given: Given[] = [];
    const refused: string[] = [];
    for (const file of files) {
      const [ending, key] = [endingOf(file), this.goesTo(file, target, files)];
      if (ending === "pdf" || key !== null) given.push({ file, key });
      // First, and each by itself: a paper then finds the entry that comes with it.
      else if ([...REFERENCES, ...PERHAPS].includes(ending)) await this.read(file);
      else refused.push(nameOf(file));
    }
    const [first, ...others] = given;
    const { tools } = this.window;
    if (first && others.length === 0 && refused.length === 0 && folders === 0) {
      await (first.key === null ? this.takeOne(first.file) : this.attachOne(first.key, first.file));
    } else if (first) {
      await this.takeMany(given, folders, refused);
    } else if (refused.length > 0) {
      await tools.run(() => Promise.reject(new Error(say("manager.notTaken", { name: refused.join(", ") }))));
    } else if (folders > 0) {
      await tools.run(() => Promise.reject(new Error(say("manager.emptyFolder"))));
    }
  }

  /** The files dropped, with the PDF files of a folder in its place. */
  private async expanded(dropped: Dropped[]): Promise<{ files: Dropped[]; folders: number }> {
    const paths = dropped.filter((file) => typeof file === "string");
    if (paths.length === 0) return { files: dropped, folders: 0 };
    let found: { files: Dropped[]; folders: number } = { files: [], folders: 0 };
    await this.window.tools.run(async () => {
      found = await this.window.library.dropped(paths);
    });
    return found;
  }

  /** Reads the references of a file. */
  private async read(file: Dropped): Promise<void> {
    let text = "";
    await this.window.tools.run(async () => {
      text = typeof file === "string" ? await this.window.library.readFile(file) : await file.text();
    });
    if (text !== "") await this.window.importText(text);
  }

  /** Takes one paper, and shows its entry. */
  private async takeOne(file: Dropped): Promise<void> {
    const { library, tools, show, told } = this.window;
    await tools.run(async () => {
      const taken = await library.takePaper(file);
      await show(taken.key);
      await told(taken.taken ? [[taken.taken, taken.key]] : []);
      const said = { New: "manager.paperNew", Joined: "manager.paperJoined", Same: "manager.paperSame" } as const;
      return say(said[taken.how], { key: taken.key });
    });
  }

  /** Attaches one file to an entry. */
  private async attachOne(key: string, file: Dropped): Promise<void> {
    await this.window.tools.run(async () => {
      const { how } = await this.window.library.attach(key, file);
      return say(how === "Same" ? "manager.fileSame" : "manager.fileJoined", { key, name: nameOf(file) });
    });
  }

  /** Takes many, while the window is used for something else. */
  private async takeMany(given: Given[], folders: number, refused: string[]): Promise<void> {
    const { tools } = this.window;
    if (this.batch.progress) {
      await tools.run(() => Promise.reject(new Error(say("manager.batch.busy"))));
      return;
    }
    const stays = this.kept && !(tools.options?.file_rule.moves ?? false);
    await this.window.ontaken(await this.batch.take(given, { folders, refused, stays }));
  }

  /** Asks for files, and attaches them to an entry. */
  async attach(entry: BibEntryRow): Promise<void> {
    const paths = await this.window.backend.chooseFiles();
    const [only, ...others] = paths;
    if (only && others.length === 0) await this.attachOne(entry.key, only);
    else if (only) await this.takeMany(paths.map((file) => ({ file, key: entry.key })), 0, []);
  }

  /** Completes entries from their DOI. */
  async complete(entries: BibEntryRow[]): Promise<void> {
    const { tools } = this.window;
    if (this.batch.progress) await tools.run(() => Promise.reject(new Error(say("manager.batch.busy"))));
    else await this.batch.complete(entries);
  }

  /** Stores the files of entries in the person's folder, or names them by the pattern: says first how many. */
  file(keys: string[], what: Filing): void {
    void this.window.tools.run(async () => {
      const plan = await this.window.library.filePlan(keys, what);
      if (plan.moves.length === 0) return say(what === "Store" ? "manager.filing.noneToStore" : "manager.filing.noneToRename");
      this.asked = { what, plan, keys };
      return null;
    });
  }

  /** Does what the person was asked about. */
  fileAsked(): void {
    const asked = this.asked;
    this.asked = null;
    if (!asked) return;
    void this.window.tools.run(async () => {
      const { count, failed } = await this.window.library.fileAway(asked.keys, asked.what);
      const said = say(asked.what === "Store" ? "manager.filing.stored" : "manager.filing.done", { count });
      if (failed.length > 0) throw new Error([`${said}.`, ...failed.slice(0, 3)].join(" "));
      return said;
    });
  }
}

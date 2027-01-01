// What the window of a file does with files: a copy of it elsewhere, exports, the version of
// someone else replaced. Each asks the person where, does it, and keeps what there is to say for
// `parts/FileNews.svelte`: what was written, or why it could not be.

import type { Backend } from "../backend/backend";
import { fileAt } from "../backend/files";
import { messageOf } from "../diagnosis/lines";
import { nameOf } from "../settings/settings";
import type { Diagnostic } from "../wire/Diagnostic";
import type { DrawingsAsked } from "../wire/DrawingsAsked";
import { copyNames, isChoice } from "../document/editions.svelte";
import type { Edition } from "../wire/Edition";
import type { ExportFormat } from "../wire/ExportFormat";
import { say, told } from "../words/words";
import type { OpenFile } from "./openFile.svelte";

/** What the window does with a path: it opens it, in place of what it shows. */
export interface Elsewhere {
  /** Opens what is at a path. */
  open: (path: string) => void;
  /** Notes that the file goes on at another path: a copy was just made there. */
  moved: (path: string) => void;
  /** Ends what is open inside the file (a drawing), before a copy of it is made; whether it could. */
  settle?: () => Promise<boolean>;
}

/** The files a window reads and writes for the person, beside the one that is open. */
export class FileWork {
  /** What was just exported: where (the first, with the names in `files`, when several were), and what could not be written as it is; until the person has seen it. */
  exported = $state<{ path: string; problems: string[]; files?: string[] } | null>(null);

  /** Where an export is being written, while it is: that of a long document takes seconds. */
  exporting = $state<string | null>(null);

  /** The files that exporting several would replace, until the person has said whether to (`parts/ReplaceBox.svelte`). */
  replaced = $state<{ files: string[]; answer: (replace: boolean) => void } | null>(null);

  /** The drawings in LaTeX code an export waits to be told about, until it is (`parts/DrawingsBox.svelte`). */
  drawings = $state<{ files: string[]; answer: (answer: DrawingsAsked | null) => void } | null>(null);

  /** The export that waits to know what it writes, asked from the window of a chapter (`parts/ChapterBox.svelte`). */
  part = $state<{ answer: (answer: "chapter" | "whole" | null) => void } | null>(null);

  /** The export that waits to know which edition it writes (`parts/EditionBox.svelte`); `undefined` gives up. */
  edition = $state<{ editions: Edition[]; format: ExportFormat; answer: (id: string | null | undefined) => void } | null>(null);

  constructor(
    private readonly backend: Backend,
    private readonly file: OpenFile,
    private readonly elsewhere: Elsewhere,
  ) {}

  /** Says why something the person asked could not be done. */
  refuse(error: unknown): void {
    this.file.refused = messageOf(error);
  }

  /** Does something; when it cannot be done, says why. Gives whether it was. */
  async attempt(work: () => Promise<void>): Promise<boolean> {
    try {
      await work();
      return true;
    } catch (error) {
      this.refuse(error);
      return false;
    }
  }

  /**
   * A message that only tells something done goes with the next key: nobody has to close it.
   * One with problems to read stays, until Escape or its button.
   */
  dismiss(event: KeyboardEvent): void {
    // Tab and F6 go to its buttons, and a key pressed on one is for it.
    if (["Control", "Shift", "Alt", "Meta", "Tab", "F6"].includes(event.key)) return;
    if (event.key !== "Escape" && event.target instanceof Element && event.target.closest("[data-told]")) return;
    this.file.told = null;
    if (this.exported && (event.key === "Escape" || this.exported.problems.length === 0)) this.exported = null;
  }

  /** Opens the address of a link in the browser, where the backend can. */
  async openAddress(address: string): Promise<void> {
    await this.attempt(async () => this.backend.openAddress?.(address));
  }

  /** Opens what was just exported in its program, or shows it in its folder. */
  async openExported(show: boolean): Promise<void> {
    const path = this.exported?.path;
    if (path) await this.attempt(() => this.backend.openExported(path, show));
  }

  /** Asks where, keeps a copy there (a file, or a folder), and goes on with the copy. */
  async saveAs(asFolder = false): Promise<void> {
    const path = await (asFolder ? this.backend.chooseNewFolder() : this.backend.chooseNewDocument(nameOf(this.file.path)));
    if (!path) return;
    // The name proposed is that of the file: taken as it is, there is no other file to make.
    if (path === this.file.path) {
      this.file.save();
      return;
    }
    await this.attempt(async () => {
      if ((await this.elsewhere.settle?.()) === false) return;
      await this.file.saveAs(path);
      this.elsewhere.moved(path);
    });
  }

  /** Asks for a folder and opens what it holds in place of this. */
  async openFolder(): Promise<void> {
    const path = await this.backend.chooseFolder();
    if (path) this.elsewhere.open(path);
  }

  /** The file was changed by someone else, and the person replaces their version. */
  async replaceTheirVersion(): Promise<void> {
    await this.attempt(() => this.file.saveOver());
  }

  /** Asks where to write, under a proposed name, and has `write` write there. It gives what it could not write as it is, null when the person gave up. */
  async exportWith(name: string, write: (path: string) => Promise<string[] | null>): Promise<void> {
    const path = await this.backend.chooseTarget(name);
    if (!path) return;
    // What was exported before is not what is being written now.
    this.exported = null;
    this.exporting = path;
    await this.attempt(async () => {
      const problems = await write(path);
      if (problems) this.exported = { path, problems };
    });
    this.exporting = null;
  }

  /**
   * Asks for a name once, and writes a PDF of each edition beside it, under that name and the edition's: "exam - Answer
   * key.pdf". Says at the end which files were written, those before one that could not be too. `before` is done once
   * there is a place; `slides` is for the editions of a presentation.
   */
  async exportEach(
    name: string,
    editions: readonly Edition[],
    write: (path: string, edition: string) => Promise<Diagnostic[]>,
    before: () => Promise<void>,
    slides = false,
  ): Promise<void> {
    const chosen = await this.backend.chooseTarget(name);
    if (!chosen) return;
    const plain = chosen.replace(/\.pdf$/i, "");
    const names = copyNames(editions, slides);
    const files = editions.map(({ id }, rank) => ({ id, name: names[rank], path: `${plain}${names[rank] && ` - ${names[rank]}`}.pdf` }));
    // The system asked about the name that was typed.
    if (!(await this.mayReplace(files.map((file) => file.path).filter((path) => path !== chosen)))) return;
    this.exported = null;
    const written: string[] = [];
    const problems: string[] = [];
    await this.attempt(async () => {
      await before();
      for (const file of files) {
        this.exporting = file.path;
        const found = await write(file.path, file.id);
        written.push(file.path);
        problems.push(...found.map(({ message }) => say("export.ofCopy", { copy: file.name || fileAt(file.path), problem: told(message) })));
      }
    });
    this.exporting = null;
    const [first] = written;
    if (first !== undefined) this.exported = { path: first, problems, files: written.map(fileAt) };
  }

  /** Asks whether files may be replaced, when some of `paths` are there. */
  private async mayReplace(paths: string[]): Promise<boolean> {
    const reply = await this.backend.call({ type: "FilesThere", value: { paths } });
    const files = reply.type === "FilesThere" ? reply.value : [];
    if (files.length === 0) return true;
    return new Promise((resolve) => {
      const answer = (replace: boolean) => {
        this.replaced = null;
        resolve(replace);
      };
      this.replaced = { files, answer };
    });
  }

  /**
   * Exports from the window of a chapter, once the person has said what: the chapter alone, under its own name,
   * or the whole document. `name` makes the proposed name from that of either.
   */
  async exportPart(format: ExportFormat, names: { chapter: string; whole: string }, name: (of: string) => string): Promise<void> {
    const part = await new Promise<"chapter" | "whole" | null>((resolve) => {
      const answer = (given: "chapter" | "whole" | null) => {
        this.part = null;
        resolve(given);
      };
      this.part = { answer };
    });
    if (part) await this.exportAs(format, name(names[part]), part === "chapter");
  }

  /** Asks which edition is meant when there are several; null for the only one, undefined when the person gave up. */
  private async whichEdition(format: ExportFormat): Promise<string | null | undefined> {
    this.file.flush();
    const editions = await this.file.editions(format);
    if (!isChoice(editions)) return null;
    return new Promise((resolve) => {
      const answer = (given: string | null | undefined) => {
        this.edition = null;
        resolve(given);
      };
      this.edition = { editions, format, answer };
    });
  }

  /** Asks where to write, under a proposed name, and exports in another format there. */
  async exportAs(format: ExportFormat, name: string, chapterOnly = false): Promise<void> {
    const edition = await this.whichEdition(format);
    if (edition === undefined) return;
    const ask = (files: string[]) =>
      new Promise<DrawingsAsked | null>((resolve) => {
        const answer = (given: DrawingsAsked | null) => {
          this.drawings = null;
          resolve(given);
        };
        this.drawings = { files, answer };
      });
    return this.exportWith(name, async (path) => {
      const problems = await this.file.exportAs(format, path, ask, chapterOnly, edition);
      return problems && problems.map((problem) => problem.message);
    });
  }
}

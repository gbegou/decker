// What is done to many entries or files one after the other: papers dropped by the hundred, entries
// completed from their DOI. The window stays free meanwhile: it shows how far it is, and can stop. What
// was done until then stays, and is one step of undo. The box that shows it is BatchBox.

import { say, told } from "$ui/words/words";
import { compared, takenOf } from "$ui/library/browse";
import type { OpenLibrary } from "$ui/library/open.svelte";
import type { BibEntryRow } from "$ui/wire/BibEntryRow";
import type { Dropped } from "./backend";

/** What is being done. */
interface Progress {
  /** The sentence that says how far it is. */
  name: "manager.batch.adding" | "manager.batch.completing";
  done: number;
  total: number;
}

/** What became of it. */
export interface BatchResult {
  /** A sentence for each kind of outcome that there was. */
  lines: string[];
  /** Why some could not be done, a sentence each. */
  failures: string[];
  /** The new entries. */
  added: string[];
  /** Entries that got another key than theirs: the key that was taken, and the one they got. */
  apart: [string, string][];
}

/** A file, and the entry it goes to; without one it is a paper, which finds or makes its entry. */
export interface Given {
  file: Dropped;
  key: string | null;
}

/** The sentence with a count, when there is something to count. */
const counted = (name: Parameters<typeof say>[0], count: number): string[] => (count > 0 ? [say(name, { count })] : []);

/** Why something failed, as a sentence. */
const reason = (error: unknown): string => told(error instanceof Error ? error.message : String(error));

/** The name of a file, without its folder. */
export const nameOf = (file: Dropped): string => (typeof file === "string" ? (file.split(/[\\/]/).pop() ?? file) : file.name);

/** The one thing of this kind that is done now in a window, and what became of the last. */
export class Batch {
  progress: Progress | null = $state.raw(null);
  result: BatchResult | null = $state.raw(null);
  /** Whether the person asked to stop. */
  private stopped = false;

  constructor(private readonly library: OpenLibrary) {}

  /** Stops after the one that is being done. */
  stop(): void {
    this.stopped = true;
  }

  /** Does `one` for each, with the number that makes one step of undo of them. Gives how many were left. */
  private async each<T>(name: Progress["name"], all: T[], one: (each: T, group: number) => Promise<void>): Promise<number> {
    this.stopped = false;
    this.result = null;
    const group = Date.now();
    let done = 0;
    this.progress = { name, done, total: all.length };
    try {
      for (const each of all) {
        if (this.stopped) break;
        await one(each, group);
        done += 1;
        this.progress = { name, done, total: all.length };
      }
    } finally {
      this.progress = null;
    }
    return all.length - done;
  }

  /** Takes files. `stays` says that their copies stay in the person's folder after Undo. */
  async take(files: Given[], more: { folders: number; refused: string[]; stays: boolean }): Promise<BatchResult> {
    const [added, failures, apart]: [string[], string[], [string, string][]] = [[], [], []];
    let [joined, same, unidentified] = [0, 0, 0];
    const left = await this.each("manager.batch.adding", files, async ({ file, key }, group) => {
      try {
        const taken = key === null ? await this.library.takePaper(file, group) : await this.library.attach(key, file, group);
        if (taken.how === "New") {
          added.push(taken.key);
          if (!taken.identified) unidentified += 1;
          if (taken.taken) apart.push([taken.taken, taken.key]);
        } else if (taken.how === "Joined") joined += 1;
        else same += 1;
      } catch (error) {
        failures.push(reason(error));
      }
    });
    const lines = [
      ...counted("manager.batch.added", added.length),
      ...counted("manager.batch.joined", joined),
      ...counted("manager.batch.same", same),
      ...counted("manager.batch.unidentified", unidentified),
      ...counted("manager.batch.failed", failures.length),
      ...(more.refused.length > 0 ? [say("manager.batch.refused", { count: more.refused.length, names: more.refused.slice(0, 5).join(", ") })] : []),
      ...counted("manager.batch.left", left),
      ...(more.folders > 0 ? [say("manager.batch.folder")] : []),
      ...(more.stays && added.length + joined > 0 ? [say("manager.batch.stays")] : []),
    ];
    return (this.result = { lines, failures, added, apart });
  }

  /**
   * Looks up the entries that have a DOI or an arXiv ID, one after the other, and writes what each
   * lacks. A value that is there is never replaced: for that, the record of one entry is shown.
   */
  async complete(entries: BibEntryRow[]): Promise<BatchResult> {
    const failures: string[] = [];
    let [completed, whole] = [0, 0];
    const known = entries.filter((entry) => identifierOf(entry) !== "");
    const left = await this.each("manager.batch.completing", known, async (entry, group) => {
      try {
        const record = await this.library.lookUp(identifierOf(entry));
        if (!record) throw new Error(say("manager.batch.notAllowed"));
        const rows = compared(entry.fields, record.fields).filter((row) => row.now.trim() === "");
        // decker calls every paper an article until it knows better.
        const unsure = entry.kind === "misc" || (entry.kind === "article" && entry.container === "");
        const kind = unsure && record.kind !== entry.kind ? record.kind : null;
        if (rows.length === 0 && kind === null) {
          whole += 1;
          return;
        }
        await this.library.takeFields(entry.key, kind, null, takenOf(rows), group);
        completed += 1;
      } catch (error) {
        failures.push(`${entry.key}: ${reason(error)}`);
      }
    });
    const lines = [
      ...counted("manager.batch.completed", completed),
      ...counted("manager.batch.whole", whole),
      ...counted("manager.batch.noIdentifier", entries.length - known.length),
      ...counted("manager.batch.notCompleted", failures.length),
      ...counted("manager.batch.left", left),
    ];
    return (this.result = { lines, failures, added: [], apart: [] });
  }
}

/** What an entry is identified by: its DOI, its arXiv id, or an address that may hold one. */
export function identifierOf(entry: BibEntryRow): string {
  const value = (name: string): string => entry.fields.find((field) => field.name === name)?.value ?? "";
  return value("doi") || (value("eprint") && `arXiv:${value("eprint")}`) || value("url");
}

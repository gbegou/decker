// Leaving a file: before the window closes it, or shows another in its place, the person is asked
// what becomes of the changes that are not saved. Every way out goes through here: the Close
// command, a new or another file, an import, the button that closes the window of the app.
//
// The recovery copy (kept by the Rust side) is for when the program stops by itself. A person who
// closes a file on purpose is asked, and what they answer is done.

import type { OpenFile } from "./openFile.svelte";

/** What becomes of the changes: written, dropped, or the file stays open. */
export type Answer = "save" | "drop" | "stay";

export class Leaving {
  /** The question on screen: about which file, and what to call with the answer. */
  asked = $state.raw<{ name: string; answer: (answer: Answer) => void } | null>(null);
  /** Whether what is being done may leave the file already: it may ask to leave it again on its way. */
  private going = false;
  /** Whether the changes are dropped when the file is closed. */
  private drops = false;

  /**
   * Does `go`, which leaves the file the window shows (`null`: it shows none), once its changes
   * are saved or the person drops them. When they stay, or it cannot be saved, `go` is not done
   * and the file stays as it is.
   */
  async leave(file: OpenFile | null, go: () => Promise<void>): Promise<void> {
    if (this.going || !file) return go();
    if (this.asked || !(await this.settled(file))) return;
    this.going = true;
    try {
      await go();
    } finally {
      this.going = this.drops = false;
    }
  }

  /** Closes the file the window leaves, without its changes when the person dropped them. */
  async close(file: OpenFile | null): Promise<void> {
    if (this.drops) await file?.dropChanges();
    await file?.close();
  }

  /** Whether the file may be left: it holds nothing unsaved, or the person said what to do with it. */
  private async settled(file: OpenFile): Promise<boolean> {
    if (!(await file.isUnsaved())) return true;
    const answer = await new Promise<Answer>((answered) => {
      this.asked = { name: file.name, answer: answered };
    });
    this.asked = null;
    this.drops = answer === "drop";
    return answer === "save" ? file.saveNow() : this.drops;
  }
}

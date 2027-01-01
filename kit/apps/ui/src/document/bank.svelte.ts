// Questions picked from another document: what decker Write asks the host, and what the window shows meanwhile (the
// questions to choose from, then what did not come along). The box is parts/BankPicker.svelte.

import type { Backend } from "../backend/backend";
import { say } from "../words/words";
import type { Bank } from "../wire/Bank";
import type { BroughtQuestions } from "../wire/BroughtQuestions";
import type { Question } from "../wire/Question";
import type { DocumentCalls } from "./calls";

/** What picking needs of an open document. */
type Picking = Pick<DocumentCalls, "bank" | "bringQuestions"> & { refused: string | null };

/** Whether something did not come along as it was, that the person should know of. */
export function toTell(brought: BroughtQuestions): boolean {
  return brought.missing.length + brought.notations.length + brought.definitions.length + brought.values.length > 0;
}

/** The questions that have every word typed, in their text, their heading or their tags. */
export function matching(questions: readonly Question[], typed: string): Question[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  return questions.filter((one) => {
    const text = [one.text, one.section, ...one.tags].join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** The points of some questions, added up. */
export function pointsOf(questions: readonly Question[]): number {
  return questions.reduce((total, one) => total + (one.points ?? 0), 0);
}

/** What a window has under way with banks of questions. */
export class BankPicking {
  /** The bank being chosen from; `null` when the box is closed. */
  picker = $state.raw<{ path: string; bank: Bank } | null>(null);
  /** What did not come along the last time; `null` once the person has read it. */
  brought = $state.raw<BroughtQuestions | null>(null);
  /** The bank opened last, which opens again by itself. */
  private last: string | null = null;

  constructor(
    private readonly backend: Pick<Backend, "chooseDocument">,
    private readonly document: Picking,
  ) {}

  /** Shows the questions of the bank used last, or asks for one. */
  async open(): Promise<void> {
    if (this.last) await this.read(this.last);
    else await this.choose();
  }

  /** Asks for a bank and shows its questions. */
  async choose(): Promise<void> {
    const path = await this.backend.chooseDocument(say("file.chooseBank"));
    if (path) await this.read(path);
  }

  /** Shows the questions of a bank. */
  async read(path: string): Promise<void> {
    await this.attempt(async () => {
      this.picker = { path, bank: await this.document.bank(path) };
      this.last = path;
    });
  }

  /** Copies the questions chosen, in the order of their document, and closes the box. */
  async bring(ranks: number[]): Promise<void> {
    const path = this.picker?.path;
    this.picker = null;
    if (path === undefined || ranks.length === 0) return;
    await this.attempt(async () => {
      const brought = await this.document.bringQuestions(path, [...ranks].sort((one, other) => one - other));
      this.brought = brought && toTell(brought) ? brought : null;
    });
  }

  /** Does something; when it fails, the window says why and the bank is asked for the next time. */
  private async attempt(work: () => Promise<void>): Promise<void> {
    try {
      await work();
    } catch (error) {
      this.last = null;
      this.document.refused = error instanceof Error ? error.message : String(error);
    }
  }
}

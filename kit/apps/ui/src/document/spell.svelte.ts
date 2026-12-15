// What the window knows about spelling in an open document, and what it asks the session.
//
// The session reports misspelt words with its deltas (`receive`). Where they are on the
// pages is asked once a moment after the pages changed, for the pages on screen only
// (`refresh`), never for each key. Questions about one word (suggestions) and the person's
// answers (replace, ignore, add) are calls. The pure logic is in `spelling.ts`.

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import { keepSpelling, spellingWanted } from "../settings/spelling";
import type { LanguageUse } from "../wire/LanguageUse";
import type { Misspellings } from "../wire/Misspellings";
import type { Position } from "../wire/Position";
import type { SessionId } from "../wire/SessionId";
import type { Squiggle } from "../wire/Squiggle";
import type { Suggestion } from "../wire/Suggestion";
import { afterReport, applyMisspellings, type MisspeltWords } from "./spelling";

export class Spell {
  /** Whether misspelt words are underlined. The person's choice, kept between runs. */
  on = $state(spellingWanted());
  /** The misspelt words of the blocks that have some, as the session last reported. */
  words = $state.raw<MisspeltWords>(new Map());
  /** Where those words are on the pages shown, as the host last said. */
  squiggles = $state.raw<Squiggle[]>([]);
  /** The languages found in the text that have no dictionary, each once. */
  noDictionary = $state.raw<string[]>([]);
  /** The folder where a dictionary can be put; empty until it is known. */
  folder = $state("");

  /** The number of the last question about boxes: an older answer is dropped. */
  private asked = 0;

  constructor(
    private backend: Backend,
    private session: SessionId,
  ) {}

  /** Tells the session the person's choice when it is "off", since the session starts "on". */
  start(): void {
    if (!this.on) void this.backend.call({ type: "SetSpelling", value: { session: this.session, on: false } });
  }

  /** Takes in what a delta said about spelling (`null` when it said nothing). */
  receive(reported: Misspellings | null): void {
    if (reported === null || !this.on) return;
    this.words = applyMisspellings(this.words, reported);
    this.squiggles = afterReport(this.squiggles, reported, this.words);
    const fresh = reported.no_dictionary.filter((tag) => !this.noDictionary.includes(tag));
    if (fresh.length > 0) {
      this.noDictionary = [...this.noDictionary, ...fresh];
      if (this.folder === "") void this.askFolder();
    }
  }

  /** Turns the underlining on or off, and keeps the choice for the next run. */
  setOn(on: boolean): void {
    this.on = on;
    keepSpelling(on);
    if (!on) {
      this.words = new Map();
      this.squiggles = [];
    }
    void this.backend.call({ type: "SetSpelling", value: { session: this.session, on } });
  }

  /** Asks where the misspelt words of the pages `first` to `last` are, and keeps the answer. */
  async refresh(first: number, last: number): Promise<void> {
    const asking = ++this.asked;
    const reply = await this.backend.call({ type: "Squiggles", value: { session: this.session, first, last } });
    if (asking !== this.asked || !this.on) return;
    if (reply.type === "Squiggles") this.squiggles = reply.value;
  }

  /** The word at a place and what could replace it; `null` when there is no word there. */
  async suggest(at: Position): Promise<Suggestion | null> {
    const reply = await this.backend.call({ type: "Suggest", value: { session: this.session, at } });
    return reply.type === "Suggestions" ? reply.value : null;
  }

  /** Replaces the word at a place by another: one step of undo. */
  replace(at: Position, withWord: string): Promise<void> {
    return this.act({ type: "ReplaceWord", value: { session: this.session, at, with: withWord } });
  }

  /** Accepts a word until the document is closed. */
  ignoreOnce(word: string): Promise<void> {
    return this.act({ type: "IgnoreWordOnce", value: { session: this.session, word } });
  }

  /** Accepts a word in this document for good (`spelling.txt` in its folder). */
  ignoreInDocument(word: string): Promise<void> {
    return this.act({ type: "IgnoreWordInDocument", value: { session: this.session, word } });
  }

  /** Accepts a word in every document (the person's `words.txt`). */
  addToDictionary(word: string): Promise<void> {
    return this.act({ type: "AddWordToDictionary", value: { session: this.session, word } });
  }

  /** The languages the document uses, and which of them have a dictionary. */
  async languages(): Promise<LanguageUse[]> {
    const reply = await this.backend.call({ type: "Languages", value: { session: this.session } });
    return reply.type === "Languages" ? reply.value : [];
  }

  /** Stops saying that a language has no dictionary. */
  dismiss(tag: string): void {
    this.noDictionary = this.noDictionary.filter((known) => known !== tag);
  }

  /** Asks where the person can put a dictionary. */
  private async askFolder(): Promise<void> {
    const reply = await this.backend.call({ type: "DictionaryFolder", value: { session: this.session } });
    if (reply.type === "Path") this.folder = reply.value;
  }

  /** Makes a call that answers "done" or a refusal; throws `CallFailed` with the reason. */
  private async act(call: Parameters<Backend["call"]>[0]): Promise<void> {
    const reply = await this.backend.call(call);
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }
}

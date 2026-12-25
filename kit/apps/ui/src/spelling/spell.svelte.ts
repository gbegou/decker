// What a window knows about spelling that is the same for a document and a presentation:
// the switch, the languages with no dictionary, and the calls about one word.
//
// The two kinds of session answer the same calls (suggestions, replace, ignore, add,
// languages); a call names a word by a `SpellPlace`, which says in which kind of text it
// is. What differs is how the misspelled words are kept and where they are drawn: that is
// in the two subclasses (`document/spell.svelte.ts`, `slides/spell.svelte.ts`).

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import { keepSpelling, spellingWanted } from "../settings/spelling";
import type { LanguageUse } from "../wire/LanguageUse";
import type { SessionId } from "../wire/SessionId";
import type { SpellPlace } from "../wire/SpellPlace";
import type { Suggestion } from "../wire/Suggestion";

export abstract class Spell {
  /** Whether misspelled words are underlined. The person's choice, kept between runs. */
  on = $state(spellingWanted());
  /** The languages found in the text that have no dictionary, each once. */
  noDictionary = $state.raw<string[]>([]);
  /** The folder where a dictionary can be put; empty until it is known. */
  folder = $state("");

  constructor(
    protected backend: Backend,
    protected session: SessionId,
  ) {}

  /** Forgets the misspelled words and what was drawn: spelling was turned off. */
  protected abstract clear(): void;

  /** Tells the session the person's choice when it is "off", since the session starts "on". */
  start(): void {
    if (!this.on) void this.backend.call({ type: "SetSpelling", value: { session: this.session, on: false } });
  }

  /** Turns the underlining on or off, and keeps the choice for the next run. */
  setOn(on: boolean): void {
    this.on = on;
    keepSpelling(on);
    if (!on) this.clear();
    void this.backend.call({ type: "SetSpelling", value: { session: this.session, on } });
  }

  /** Notes the languages a report said have no dictionary, and asks where one can be put. */
  protected missing(tags: string[]): void {
    const fresh = tags.filter((tag) => !this.noDictionary.includes(tag));
    if (fresh.length === 0) return;
    this.noDictionary = [...this.noDictionary, ...fresh];
    if (this.folder === "") void this.askFolder();
  }

  /** The word at a place and what could replace it; `null` when there is no word there. */
  async suggest(at: SpellPlace): Promise<Suggestion | null> {
    const reply = await this.backend.call({ type: "Suggest", value: { session: this.session, at } });
    return reply.type === "Suggestions" ? reply.value : null;
  }

  /** Replaces the word at a place by another: one step of undo. */
  replace(at: SpellPlace, withWord: string): Promise<void> {
    return this.act({ type: "ReplaceWord", value: { session: this.session, at, with: withWord } });
  }

  /** Accepts a word until the document or presentation is closed. */
  ignoreOnce(word: string): Promise<void> {
    return this.act({ type: "IgnoreWordOnce", value: { session: this.session, word } });
  }

  /** Accepts a word here for good (`spelling.txt` in the folder). */
  ignoreInDocument(word: string): Promise<void> {
    return this.act({ type: "IgnoreWordInDocument", value: { session: this.session, word } });
  }

  /** Accepts a word in every document (the person's `words.txt`). */
  addToDictionary(word: string): Promise<void> {
    return this.act({ type: "AddWordToDictionary", value: { session: this.session, word } });
  }

  /** The languages in use, and which of them have a dictionary. */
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

// The keys of entries that are made again, and those that two entries would share: what is asked of
// the library and of the open documents. The boxes that show it are KeysBox and ToldApart.

import { say, told } from "$ui/words/words";
import { toldApart } from "$ui/library/places";
import type { OpenLibrary } from "$ui/library/open.svelte";
import type { BibEntryRow } from "$ui/wire/BibEntryRow";
import type { Citing } from "$ui/wire/Citing";
import type { Tools } from "./tools";

/** Keys about to change, some of them cited: the person is asked. */
export interface Regeneration {
  /** The key each entry has, and the one it would get. */
  changes: [string, string][];
  /** Where the old ones are cited. */
  citing: Citing[];
  /** A change that is more than keys made by the pattern: a key typed or proposed, entries merged. */
  own?: { title: string; write: () => Promise<void> };
}

/** Entries that got another key than theirs, because it was taken. */
export interface Apart {
  /** The key that was taken, and the one the entry got. */
  pairs: [string, string][];
  /** The entries that were there and can be renamed too: nobody cites them, and they have a title. */
  free: string[];
}

/** What the changes need of the window of the bibliography. */
interface Window {
  library: OpenLibrary;
  tools: Tools;
  /** Reads the entries again. */
  read: () => Promise<BibEntryRow[]>;
  /** Told of the keys that changed, so that what was chosen stays so. */
  onrenamed: (renamed: [string, string][]) => void;
}

/** The changes of keys in the window of a bibliography, with what is being asked and told. */
export class NewKeys {
  /** Keys that are cited and about to change: the person is asked. */
  asked: Regeneration | null = $state.raw(null);
  /** The entries that just got another key than theirs. */
  apart: Apart | null = $state.raw(null);

  /** The window it is of. */
  private readonly window: Window;

  constructor(window: Window) {
    this.window = window;
  }

  /** Makes the keys of entries again, by the pattern; asks first when one is cited. `also` is a document to look in even when it is closed. */
  make(keys: string[], also: string | null): void {
    const { library, tools } = this.window;
    void tools.run(async () => {
      const changes = await library.newKeys(keys);
      const citing = changes.length > 0 ? await this.citedIn(changes, also) : [];
      if (citing.length === 0) return this.write(keys, []);
      this.asked = { changes, citing };
      return null;
    });
  }

  /** Where the keys that change are cited, each document under a name of its own. */
  private async citedIn(changes: [string, string][], also: string | null): Promise<Citing[]> {
    const citing = await this.window.library.citedIn(changes.map(([from]) => from), also);
    const places = citing.map((one) => one.place);
    const named = toldApart(places, [...places, ...this.window.tools.places]);
    return citing.map((one, rank) => ({ ...one, place: named[rank] ?? one.place }));
  }

  /** Makes a change by which these keys become others; asks first, under this title, when one is cited. */
  async before(changes: [string, string][], title: string, write: () => Promise<void>): Promise<null> {
    const citing = changes.length > 0 ? await this.citedIn(changes, null) : [];
    if (citing.length > 0) this.asked = { changes, citing, own: { title, write } };
    else await write();
    return null;
  }

  /** Changes what the person was asked about, and has these documents follow. */
  answer(keys: string[], places: Citing[]): void {
    const asked = this.asked;
    this.asked = null;
    void this.window.tools.run(async () => {
      if (!asked?.own) return this.write(keys, places);
      await asked.own.write();
      return this.followed(asked.changes, asked.changes.length, places);
    });
  }

  /** Gives entries their new keys, in the library and in these documents. */
  private async write(keys: string[], places: Citing[]): Promise<string> {
    const { library, onrenamed } = this.window;
    const done = await library.changeBibEntries({ type: "MakeKeys", value: { keys } });
    try {
      return await this.followed(done.renamed, done.count, places);
    } finally {
      await this.told(done.told_apart);
      onrenamed(done.renamed);
    }
  }

  /** Has these documents take the keys that changed, and says which did. */
  private async followed(renamed: [string, string][], count: number, places: Citing[]): Promise<string> {
    const { names, why } = await this.follow(places, renamed);
    const said = names.length > 0 ? say("manager.keysFollowed", { count, names: names.join(", ") }) : say("manager.keysMade", { count });
    if (why.length > 0) throw new Error([said, ...why].join(". "));
    return said;
  }

  /** Has open documents take the keys that changed. Gives the names of those that did, and why others did not. */
  private async follow(places: Citing[], renamed: [string, string][]): Promise<{ names: string[]; why: string[] }> {
    const [names, why]: [string[], string[]] = [[], []];
    for (const { place } of places) {
      try {
        const { clashes } = await this.window.library.followKeys(place.place, renamed);
        names.push(place.name);
        if (clashes.length > 0) why.push(say("manager.newKeys.kept", { name: place.name, keys: clashes.join(", ") }));
      } catch (error) {
        why.push(told(error instanceof Error ? error.message : String(error)));
      }
    }
    return { names, why };
  }

  /** Says which entries got another key than theirs, and whether those that were there may change theirs too. */
  async told(pairs: [string, string][]): Promise<void> {
    const all = await this.window.read();
    if (pairs.length === 0) {
      this.apart = null;
      return;
    }
    const cited = new Set((await this.window.library.citedIn(pairs.flat(), null)).flatMap((one) => one.counts.map(([key]) => key)));
    const titled = (key: string): boolean => (all.find((entry) => entry.key === key)?.title ?? "") !== "";
    const free = pairs.filter(([taken, key]) => !cited.has(taken) && !cited.has(key) && titled(taken)).map(([taken]) => taken);
    this.apart = { pairs, free: [...new Set(free)] };
  }

  /** Puts a title word after the keys of the entries that were there, too. */
  renameBoth(): void {
    const keys = this.apart?.free ?? [];
    void this.window.tools.run(async () => {
      const done = await this.window.library.changeBibEntries({ type: "TellApart", value: { keys } });
      this.apart = null;
      this.window.onrenamed(done.renamed);
      return say("manager.renamedBoth", { keys: done.renamed.map(([, to]) => to).join(", ") });
    });
  }
}

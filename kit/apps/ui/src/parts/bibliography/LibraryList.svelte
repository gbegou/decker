<!--
  The library in the panel: the file it is read from, and its entries as a list to
  cite from.

  "Cite" and "Add to document" copy the entry into the document's `.bib` file as the text
  it was written in, if the document does not have it; an entry the document has with other
  content is a clash, and the person says which one is kept, or both. The list is long, so only the
  first entries are drawn and "Show more" draws more: the Rust side sent summaries of all of
  them at once, the page does not draw thousands of rows.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { LibraryView } from "../../wire/LibraryView";
  import type { OnClash } from "../../wire/OnClash";
  import type { LibraryEntry } from "../../wire/LibraryEntry";
  import { say } from "../../words/words";
  import ClashNotice from "../library/ClashNotice.svelte";
  import LibraryBar from "../library/LibraryBar.svelte";
  import LibraryRow from "./LibraryRow.svelte";
  import { citationOf } from "./bibEntries";

  /** How many rows are drawn at first, and added by each "Show more". */
  const PAGE = 100;

  interface Props {
    document: OpenDocument;
    library: LibraryView | null;
    /** The entries to list: searched, filtered and sorted by the panel. */
    shown: LibraryEntry[];
    known: KeywordCount[];
    /** Runs a change, saying what it did or why it failed; gives whether it worked. */
    run: (job: () => Promise<string | null | undefined>) => Promise<boolean>;
    /** Asks the library again (`reload` reads its file again). */
    refresh: (reload?: boolean) => Promise<void>;
    onwent?: () => void;
  }
  let { document, library, shown, known, run, refresh, onwent }: Props = $props();

  let limit = $state(PAGE);
  let selected = $state<string[]>([]);
  /** Entries that could not be copied because the document has the key with other content. */
  let clash: { keys: string[]; cite: boolean; all: string[] } | null = $state(null);

  /** Copies entries into the document, and cites them when asked: one step of undo. */
  async function copy(keys: string[], cite: boolean, onClash: OnClash = "Ask"): Promise<void> {
    await run(async () => {
      const done = await document.changeBibEntries({ type: "FromLibrary", value: { keys, clash: onClash, cite } });
      await refresh(false);
      if (done.clashes.length > 0) {
        clash = { keys: done.clashes, cite, all: keys };
        return say("library.clash", { keys: done.clashes.join(", ") });
      }
      clash = null;
      selected = [];
      if (cite) onwent?.();
      if (done.copied.length > 0) return say("library.added", { keys: done.copied.join(", ") });
      return done.told_apart.length > 0 ? say("library.thereAs", { keys: done.told_apart.map(([, key]) => key).join(", ") }) : say("library.nothingToAdd");
    });
  }

  /** Keeps the document's entry of a clashing key: only the citation is put. */
  function keepMine(): void {
    if (clash?.cite) {
      document.input({ type: "Put", value: [citationOf(clash.all)] });
      onwent?.();
    }
    clash = null;
  }

  async function setKeywords(key: string, keywords: string[]): Promise<void> {
    await run(async () => {
      await document.changeLibrary({ type: "SetKeywords", value: { key, keywords } });
      await refresh(false);
      return null;
    });
  }

  function select(key: string, on: boolean): void {
    selected = on ? [...selected, key] : selected.filter((one) => one !== key);
  }
</script>

<div class="library">
  <LibraryBar {document} kind="Bibliography" path={library?.path} error={library?.error} none={say("library.none")} {run} {refresh} />
  {#if clash}
    <ClashNotice
      message={say("library.clash", { keys: clash.keys.join(", ") })}
      onkeep={keepMine}
      ontake={() => void copy(clash?.all ?? [], clash?.cite ?? false, "Replace")}
      onboth={() => void copy(clash?.all ?? [], clash?.cite ?? false, "KeepBoth")}
    />
  {/if}
  {#if library?.path && !library.error}
    <p class="count">{say("library.count", { count: library.entries.length })}</p>
  {/if}
  {#if selected.length > 0}
    <button type="button" class="many" onclick={() => void copy(selected, false)}>{say("library.addSelected", { count: selected.length })}</button>
  {/if}
  {#each shown.slice(0, limit) as entry (entry.key)}
    <LibraryRow
      {entry}
      {known}
      selected={selected.includes(entry.key)}
      onselect={(on) => select(entry.key, on)}
      oncite={() => void copy([entry.key], true)}
      onadd={() => void copy([entry.key], false)}
      onkeywords={(keywords) => void setKeywords(entry.key, keywords)}
    />
  {:else}
    <!-- Without a library the line above says so, and what to do. -->
    {#if library?.path && !library.error}<p class="empty">{say(library.entries.length ? "bibliography.noMatch" : "bibliography.none")}</p>{/if}
  {/each}
  {#if shown.length > limit}
    <button type="button" onclick={() => (limit += PAGE * 2)}>{say("library.showMore", { count: shown.length - limit })}</button>
  {/if}
</div>

<style>
  .library {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .count,
  .empty {
    color: var(--ink-soft);
    overflow-wrap: anywhere;
  }
  .count {
    font-size: var(--text-small);
  }
</style>

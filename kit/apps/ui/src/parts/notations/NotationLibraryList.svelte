<!--
  The notation library in the panel: the file it is read from, and its entries as a
  list to take from, by group, searched by the panel.

  "Insert" and "Add to document" copy the entry into the document's `notations.toml` as it
  was written, with every entry, style and group it depends on, in one step of undo; several
  selected entries are added in one step. An entry the document has with other content is a
  clash, and the person says which one is kept (`ClashNotice`). The list is long, so only the
  first entries are drawn and "Show more" draws more: the Rust side sent short summaries of
  all of them at once.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { LibraryNotation } from "../../wire/LibraryNotation";
  import type { NotationLibraryView } from "../../wire/NotationLibraryView";
  import { say } from "../../words/words";
  import ClashNotice from "../library/ClashNotice.svelte";
  import LibraryBar from "../library/LibraryBar.svelte";
  import NotationLibraryRow from "./NotationLibraryRow.svelte";
  import { librarySections } from "./notations";

  /** How many rows are drawn at first, and added by each "Show more". */
  const PAGE = 100;

  interface Props {
    document: OpenDocument;
    library: NotationLibraryView | null;
    /** The language of the document, for the titles of the groups. */
    language: string;
    /** The entries to list: searched by the panel. */
    shown: LibraryNotation[];
    /** Runs a change, saying what it did or why it failed; gives whether it worked. */
    run: (job: () => Promise<string | null | undefined>) => Promise<boolean>;
    /** Asks the library and the document's notations again (`reload` reads the file again). */
    refresh: (reload?: boolean) => Promise<void>;
    onwent?: () => void;
    /** Puts a use of an entry the document has at the caret. */
    oninsertexisting: (name: string) => void;
  }
  let { document, library, language, shown, run, refresh, onwent, oninsertexisting }: Props = $props();

  let limit = $state(PAGE);
  let selected = $state<string[]>([]);
  /** Names that could not be copied because the document has them with other content. */
  let clash: { names: string[]; insert: boolean; all: string[] } | null = $state(null);

  const sections = $derived(librarySections(shown.slice(0, limit), library?.groups ?? [], language));

  /** Copies entries into the document, and puts the first in the text when asked: one step of undo. */
  async function copy(names: string[], insert: boolean, replace = false): Promise<void> {
    await run(async () => {
      const done = await document.changeNotations({ type: "FromLibrary", value: { names, replace, insert } });
      await refresh(false);
      if (done.clashes.length > 0) {
        clash = { names: done.clashes, insert, all: names };
        return say("notations.clash", { names: done.clashes.join(", ") });
      }
      clash = null;
      selected = [];
      if (insert) onwent?.();
      return done.copied.length > 0 ? say("notations.added", { names: done.copied.join(", ") }) : say("library.nothingToAdd");
    });
  }

  /** Keeps the document's entries of the clashing names: only the use is put in the text. */
  function keepMine(): void {
    const first = clash?.all[0];
    if (clash?.insert && first) oninsertexisting(first);
    clash = null;
  }

  function select(name: string, on: boolean): void {
    selected = on ? [...selected, name] : selected.filter((one) => one !== name);
  }
</script>

<div class="library">
  <LibraryBar {document} kind="Notations" path={library?.path} error={library?.error} none={say("notations.libraryNone")} {run} {refresh} />
  {#if clash}
    <ClashNotice
      message={say("notations.clash", { names: clash.names.join(", ") })}
      onkeep={keepMine}
      ontake={() => void copy(clash?.all ?? [], clash?.insert ?? false, true)}
    />
  {/if}
  {#if library?.path && !library.error}
    <p class="count">{say("notations.libraryCount", { count: library.entries.length })}</p>
  {/if}
  {#if selected.length > 0}
    <button type="button" class="many" onclick={() => void copy(selected, false)}>{say("library.addSelected", { count: selected.length })}</button>
  {/if}
  {#each sections as section (section.key)}
    <h3 style:padding-left="{section.depth * 10}px">{section.key === "" ? say("notations.ungrouped") : section.title}</h3>
    {#each section.entries as entry (entry.name)}
      <NotationLibraryRow
        {entry}
        selected={selected.includes(entry.name)}
        onselect={(on) => select(entry.name, on)}
        oninsert={() => void copy([entry.name], true)}
        onadd={() => void copy([entry.name], false)}
      />
    {/each}
  {:else}
    <!-- Without a library the line above says so, and what to do. -->
    {#if library?.path && !library.error}<p class="empty">{say(library.entries.length ? "notations.noMatch" : "notations.none")}</p>{/if}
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
  }
  .count {
    font-size: var(--text-small);
  }
</style>

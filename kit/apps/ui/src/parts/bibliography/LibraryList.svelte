<!--
  The master library in the panel: the file it is read from, and its works as a list to
  cite from.

  "Cite" and "Add to document" copy the work into the document's `.bib` file as the text
  it was written in, if the document does not have it; a work the document has with other
  content is a clash, and the person says which one is kept. The list is long, so only the
  first works are drawn and "Show more" draws more: the Rust side sent summaries of all of
  them at once, the page does not draw thousands of rows.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { LibraryView } from "../../wire/LibraryView";
  import type { LibraryWork } from "../../wire/LibraryWork";
  import { say } from "../../words/words";
  import LibraryRow from "./LibraryRow.svelte";
  import { citationOf } from "./works";

  /** How many rows are drawn at first, and added by each "Show more". */
  const PAGE = 100;

  interface Props {
    document: OpenDocument;
    library: LibraryView | null;
    /** The works to list: searched, filtered and sorted by the panel. */
    shown: LibraryWork[];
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
  /** Works that could not be copied because the document has the key with other content. */
  let clash: { keys: string[]; cite: boolean; all: string[] } | null = $state(null);

  async function choose(): Promise<void> {
    const path = await document.chooseLibrary();
    if (path) await setLibrary(path);
  }

  async function setLibrary(path: string | null): Promise<void> {
    await run(async () => {
      await document.changeLibrary({ type: "Choose", value: { path } });
      await refresh(true);
      return null;
    });
  }

  /** Copies works into the document, and cites them when asked: one step of undo. */
  async function copy(keys: string[], cite: boolean, replace = false): Promise<void> {
    await run(async () => {
      const done = await document.changeWorks({ type: "FromLibrary", value: { keys, replace, cite } });
      await refresh(false);
      if (done.clashes.length > 0) {
        clash = { keys: done.clashes, cite, all: keys };
        return say("library.clash", { keys: done.clashes.join(", ") });
      }
      clash = null;
      selected = [];
      if (cite) onwent?.();
      return done.copied.length > 0 ? say("library.added", { keys: done.copied.join(", ") }) : say("library.nothingToAdd");
    });
  }

  /** Keeps the document's work of a clashing key: only the citation is put. */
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
  {#if library?.path}
    <p class="path">{say("library.path", { path: library.path })}</p>
  {:else}
    <p class="path">{say("library.none")}</p>
  {/if}
  <div class="tools">
    <button type="button" onclick={() => void choose()}>{say("library.choose")}</button>
    {#if library?.path}
      <button type="button" onclick={() => void refresh(true)}>{say("library.reload")}</button>
      <button type="button" onclick={() => void setLibrary(null)}>{say("library.clear")}</button>
    {/if}
  </div>
  <p class="note">{say("library.outside")}</p>
  {#if library?.error}
    <p class="failed" role="alert">{say("library.error", { error: library.error })}</p>
  {/if}
  {#if clash}
    <div class="clash" role="alert">
      <p>{say("library.clash", { keys: clash.keys.join(", ") })}</p>
      <button type="button" onclick={keepMine}>{say("library.keepMine")}</button>
      <button type="button" onclick={() => void copy(clash?.all ?? [], clash?.cite ?? false, true)}>{say("library.takeTheirs")}</button>
    </div>
  {/if}
  {#if library?.path && !library.error}
    <p class="count">{say("library.count", { count: library.works.length })}</p>
  {/if}
  {#if selected.length > 0}
    <button type="button" class="many" onclick={() => void copy(selected, false)}>{say("library.addSelected", { count: selected.length })}</button>
  {/if}
  {#each shown.slice(0, limit) as work (work.key)}
    <LibraryRow
      {work}
      {known}
      selected={selected.includes(work.key)}
      onselect={(on) => select(work.key, on)}
      oncite={() => void copy([work.key], true)}
      onadd={() => void copy([work.key], false)}
      onkeywords={(keywords) => void setKeywords(work.key, keywords)}
    />
  {:else}
    <p class="empty">{say(library?.works.length ? "bibliography.noMatch" : "bibliography.none")}</p>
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
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  p {
    margin: 0;
  }
  .path,
  .note,
  .count,
  .empty {
    font-size: 11px;
    color: var(--ink-soft);
    overflow-wrap: anywhere;
  }
  .failed {
    color: var(--error);
    font-size: 11px;
  }
  .clash {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px;
    border: 1px solid var(--warning);
    border-radius: var(--radius);
  }
  .clash p {
    flex-basis: 100%;
  }
</style>

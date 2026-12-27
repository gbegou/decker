<!-- What can be done with several entries chosen together. -->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { spellingFor } from "$ui/parts/bibliography/keywords";
  import { authorsLine, kindLabel } from "$ui/parts/bibliography/bibEntries";
  import type { Filing } from "$ui/wire/Filing";
  import type { KeywordCount } from "$ui/wire/KeywordCount";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import { say } from "$ui/words/words";
  import AskLookUp from "./AskLookUp.svelte";
  import type { LibraryBackend } from "./backend";
  import { identifierOf } from "./batch.svelte";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
    entries: BibEntryRow[];
    /** The keywords in use, so that no other spelling is made. */
    known: KeywordCount[];
    onmerge: () => void;
    /** Makes their keys again. */
    onkeys: () => void;
    /** Looks them up at doi.org, once the person allowed it. */
    oncomplete: () => void;
    /** Stores their files in the person's folder, or names them by the pattern; not given when there is no such folder. */
    onfile: ((what: Filing) => void) | null;
    onexport: () => void;
    ondelete: () => void;
  }
  let { backend, library, tools, entries, known, onmerge, onkeys, oncomplete, onfile, onexport, ondelete }: Props = $props();

  const keys = $derived(entries.map((entry) => entry.key));
  let word = $state("");
  /** Whether the person is asked if identifiers may be looked up. */
  let asking = $state(false);
  const identified = $derived(entries.some((entry) => identifierOf(entry) !== ""));
  const withFiles = $derived(entries.some((entry) => entry.attached.length > 0));

  function complete(): void {
    asking = !(tools.options?.may_look_up ?? false);
    if (!asking) oncomplete();
  }

  async function addKeyword(): Promise<void> {
    const keyword = spellingFor(word, known);
    if (keyword.trim() === "") return;
    const done = await tools.run(async () => {
      const done = await library.changeBibEntries({ type: "AddKeyword", value: { keys, keyword } });
      return say("keywords.changed", { count: done.count });
    });
    if (done) word = "";
  }
</script>

<div class="several">
  <h2>{say("manager.chosen", { count: entries.length })}</h2>
  <div class="tools">
    <button type="button" class="main" disabled={!tools.target} onclick={() => void tools.use(keys, true)}>{say("manager.cite")}</button>
    <button type="button" disabled={!tools.target} onclick={() => void tools.use(keys, false)}>{say("manager.add")}</button>
    <button type="button" onclick={onexport}>{say("manager.export")}</button>
    <button type="button" onclick={onmerge}>{say("manager.merge")}</button>
    <button type="button" onclick={onkeys}>{say("manager.makeKeys")}</button>
    {#if identified}<button type="button" onclick={complete}>{say("manager.complete")}</button>{/if}
    {#if onfile && withFiles}
      <button type="button" onclick={() => onfile("Store")}>{say("manager.storeFiles")}</button>
      <button type="button" onclick={() => onfile("Rename")}>{say("manager.renameFiles")}</button>
    {/if}
    <button type="button" onclick={ondelete}>{say("manager.delete")}</button>
  </div>
  {#if asking}<AskLookUp {backend} {tools} onallowed={() => ((asking = false), oncomplete())} oncancel={() => (asking = false)} />{/if}
  <form class="tools" onsubmit={(event) => (event.preventDefault(), void addKeyword())}>
    <input bind:value={word} list="known-keywords" aria-label={say("manager.addKeyword")} placeholder={say("manager.addKeyword")} />
    <datalist id="known-keywords">{#each known as one (one.keyword)}<option value={one.keyword}></option>{/each}</datalist>
    <button type="submit" disabled={word.trim() === ""}>{say("manager.addKeyword")}</button>
  </form>
  <ul>
    {#each entries.slice(0, 50) as entry (entry.key)}
      <li><strong>{authorsLine(entry) || entry.key}</strong> {[entry.year, entry.title || kindLabel(entry.kind)].filter(Boolean).join(" · ")}</li>
    {/each}
  </ul>
</div>

<style>
  .several {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  h2 {
    font-size: 17px;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  ul {
    margin: 0;
    padding-left: 1.2em;
    line-height: 1.5;
  }
</style>

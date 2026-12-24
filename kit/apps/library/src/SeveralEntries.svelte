<!-- What can be done with several entries chosen together. -->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { spellingFor } from "$ui/parts/bibliography/keywords";
  import { authorsLine } from "$ui/parts/bibliography/bibEntries";
  import type { KeywordCount } from "$ui/wire/KeywordCount";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import { say } from "$ui/words/words";
  import type { Tools } from "./tools";

  interface Props {
    library: OpenLibrary;
    tools: Tools;
    entries: BibEntryRow[];
    /** The keywords in use, so that no other spelling is made. */
    known: KeywordCount[];
    onmerge: () => void;
    /** Makes their keys again. */
    onkeys: () => void;
    onexport: () => void;
    ondelete: () => void;
  }
  let { library, tools, entries, known, onmerge, onkeys, onexport, ondelete }: Props = $props();

  const keys = $derived(entries.map((entry) => entry.key));
  let word = $state("");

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
    <button type="button" onclick={ondelete}>{say("manager.delete")}</button>
  </div>
  <form class="tools" onsubmit={(event) => (event.preventDefault(), void addKeyword())}>
    <input bind:value={word} list="known-keywords" aria-label={say("manager.addKeyword")} placeholder={say("manager.addKeyword")} />
    <datalist id="known-keywords">{#each known as one (one.keyword)}<option value={one.keyword}></option>{/each}</datalist>
    <button type="submit" disabled={word.trim() === ""}>{say("manager.addKeyword")}</button>
  </form>
  <ul>
    {#each entries.slice(0, 50) as entry (entry.key)}
      <li><strong>{authorsLine(entry) || entry.key}</strong> {entry.year} · {entry.title}</li>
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

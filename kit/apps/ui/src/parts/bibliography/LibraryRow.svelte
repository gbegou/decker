<!--
  One entry of the master library in the list: a summary with its keywords (which can be
  edited in place, written to the library file at once), whether the document has it, and
  what can be done with it: cite it, add it to the document, select it with others.
-->
<script lang="ts">
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { LibraryEntry } from "../../wire/LibraryEntry";
  import { firstWords } from "../../library/summary";
  import { say } from "../../words/words";
  import KeywordChips from "./KeywordChips.svelte";
  import { authorsLine, kindLabel } from "./bibEntries";

  interface Props {
    entry: LibraryEntry;
    known: KeywordCount[];
    selected: boolean;
    onselect: (on: boolean) => void;
    oncite: () => void;
    onadd: () => void;
    onkeywords: (keywords: string[]) => void;
  }
  let { entry, known, selected, onselect, oncite, onadd, onkeywords }: Props = $props();
</script>

<article class="card entry" aria-label={entry.key}>
  <div class="head">
    <input type="checkbox" checked={selected} aria-label={say("library.select", { key: entry.key })} onchange={(event) => onselect(event.currentTarget.checked)} />
    <strong class="key">{entry.key}</strong>
    <span class="kind">{kindLabel(entry.kind)}</span>
    {#if entry.in_document}<span class="badge">{say("library.inDocument")}</span>{/if}
    {#if entry.differs}<span class="badge warn">{say("library.differs")}</span>{/if}
  </div>
  <p class="line">{authorsLine(entry, say("bibliography.and"), say("bibliography.etAl"))}{entry.year ? ` (${entry.year})` : ""}</p>
  <p class="title">{entry.title}</p>
  {#if entry.summary}<p class="line summary">{firstWords(entry.summary)}</p>{/if}
  <KeywordChips items={entry.keywords} {known} onchange={onkeywords} />
  <div class="row">
    <button type="button" onclick={oncite}>{say("bibliography.cite")}</button>
    <button type="button" onclick={onadd}>{say("library.add")}</button>
  </div>
</article>

<style>
  .kind,
  .line {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .title {
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    margin-top: 4px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
  }
</style>

<!--
  One entry of the notation library in the list: a summary, whether the document
  has it and whether the document's differs, and what can be done with it: insert it in the
  text, add it to the document's file, select it with others.
-->
<script lang="ts">
  import type { LibraryNotation } from "../../wire/LibraryNotation";
  import { say } from "../../words/words";

  interface Props {
    entry: LibraryNotation;
    selected: boolean;
    onselect: (on: boolean) => void;
    oninsert: () => void;
    onadd: () => void;
  }
  let { entry, selected, onselect, oninsert, onadd }: Props = $props();
</script>

<article class="card entry" aria-label={entry.name}>
  <div class="head">
    <input type="checkbox" checked={selected} aria-label={say("library.select", { key: entry.name })} onchange={(event) => onselect(event.currentTarget.checked)} />
    <strong class="name">{entry.name}</strong>
    <span class="kind">{say(`notations.kind.${entry.kind}`)}</span>
    {#if entry.in_document}<span class="badge">{say("library.inDocument")}</span>{/if}
    {#if entry.differs}<span class="badge warn">{say("library.differs")}</span>{/if}
  </div>
  <p class="symbol">{entry.summary}</p>
  {#if entry.description}<p class="line">{entry.description}</p>{/if}
  {#if entry.keywords.length > 0}<p class="line">{entry.keywords.join(", ")}</p>{/if}
  <div class="row">
    <button type="button" onclick={oninsert}>{say("notations.insert")}</button>
    <button type="button" onclick={onadd}>{say("library.add")}</button>
  </div>
</article>

<style>
  .kind,
  .line {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .symbol {
    font-family: var(--mono);
    font-size: var(--text-small);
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

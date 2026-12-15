<!--
  One entry of the master notations file in the list: a summary, whether the document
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

<article class="entry" aria-label={entry.name}>
  <div class="head">
    <input type="checkbox" checked={selected} aria-label={say("library.select", { key: entry.name })} onchange={(event) => onselect(event.currentTarget.checked)} />
    <strong class="name">{entry.name}</strong>
    <span class="kind">{say(`notations.kind.${entry.kind}`)}</span>
    {#if entry.in_document}<span class="mark">{say("library.inDocument")}</span>{/if}
    {#if entry.differs}<span class="mark warn">{say("library.differs")}</span>{/if}
  </div>
  <p class="symbol">{entry.summary}</p>
  {#if entry.description}<p class="line">{entry.description}</p>{/if}
  {#if entry.tags.length > 0}<p class="line">{entry.tags.join(", ")}</p>{/if}
  <div class="row">
    <button type="button" onclick={oninsert}>{say("notations.insert")}</button>
    <button type="button" onclick={onadd}>{say("library.add")}</button>
  </div>
</article>

<style>
  .entry {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    flex: none;
  }
  .head,
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
  }
  .kind,
  .line {
    color: var(--ink-soft);
    font-size: 11px;
  }
  p {
    margin: 0;
  }
  .symbol {
    font-family: ui-monospace, monospace;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .mark {
    color: var(--ink-soft);
    font-size: 11px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 0 4px;
  }
  .mark.warn {
    color: var(--warning);
    border-color: var(--warning);
  }
</style>

<!--
  One entry in the list: what it is, whether it is used, and what can be done with it.
  Small on purpose: the panel owns the state, this only draws a row.
-->
<script lang="ts">
  import type { NotationRow } from "../../wire/NotationRow";
  import type { NotationUse } from "../../wire/NotationUse";
  import { say } from "../../words/words";
  import { firstText, isUnused, symbolLine } from "./notations";

  interface Props {
    row: NotationRow;
    oninsert: () => void;
    onedit: () => void;
    onrename: () => void;
    onduplicate: () => void;
    ondelete: () => void;
    onmove: (direction: "up" | "down") => void;
    /** A click on one of its uses. */
    ongo: (use: NotationUse) => void;
    /** Takes the master file's version of this entry. Offered when it differs. */
    onupdate?: () => void;
    /** Writes this entry into the master file. Offered when a master file is set. */
    onsend?: () => void;
  }
  let { row, oninsert, onedit, onrename, onduplicate, ondelete, onmove, ongo, onupdate, onsend }: Props = $props();

  let showing = $state(false);
</script>

<article class="entry" aria-label={row.entry.name}>
  <div class="head">
    <strong class="name">{row.entry.name}</strong>
    <span class="kind">{say(`notations.kind.${row.entry.kind}`)}</span>
    {#if isUnused(row)}<span class="mark" title={say("notations.unusedHelp")}>{say("notations.unused")}</span>{/if}
    {#if row.differs}<span class="mark" title={say("library.differsFromLibrary")}>{say("library.differsFromLibrary")}</span>{/if}
    {#if row.in_library === false}<span class="note">{say("library.notInLibrary")}</span>{/if}
  </div>
  <p class="symbol">{symbolLine(row.entry)}</p>
  {#if firstText(row.entry.description)}<p class="line">{firstText(row.entry.description)}</p>{/if}
  <div class="row">
    <button type="button" onclick={oninsert}>{say("notations.insert")}</button>
    <button type="button" onclick={onedit}>{say("notations.edit")}</button>
    <button type="button" onclick={onrename}>{say("notations.rename")}</button>
    <button type="button" onclick={onduplicate}>{say("notations.duplicate")}</button>
    <button type="button" onclick={ondelete}>{say("notations.delete")}</button>
    <button type="button" aria-label={say("notations.up")} title={say("notations.up")} onclick={() => onmove("up")}>↑</button>
    <button type="button" aria-label={say("notations.down")} title={say("notations.down")} onclick={() => onmove("down")}>↓</button>
    {#if row.differs && onupdate}<button type="button" onclick={onupdate}>{say("library.update")}</button>{/if}
    {#if onsend}<button type="button" onclick={onsend}>{say("library.send")}</button>{/if}
    {#if row.uses.length > 0}
      <button type="button" aria-expanded={showing} onclick={() => (showing = !showing)}>
        {say("notations.uses", { count: row.uses.length })}
      </button>
    {/if}
  </div>
  {#if showing}
    <ul class="uses">
      {#each row.uses as use, number (number)}
        <li><button type="button" onclick={() => ongo(use)}>{use.context}</button></li>
      {/each}
    </ul>
  {/if}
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
  .note,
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
    color: var(--warning);
    font-size: 11px;
    border: 1px solid var(--warning);
    border-radius: var(--radius);
    padding: 0 4px;
  }
  .uses {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .uses button {
    border: 0;
    background: none;
    padding: 2px 0;
    text-align: left;
    cursor: pointer;
    color: var(--accent);
    font: inherit;
  }
</style>

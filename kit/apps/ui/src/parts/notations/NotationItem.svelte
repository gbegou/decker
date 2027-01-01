<!--
  One entry in the list: what it is, whether it is used, and what can be done with it.
  Small on purpose: the panel owns the state, this only draws a row.
-->
<script lang="ts">
  import type { NotationRow } from "../../wire/NotationRow";
  import type { NotationUse } from "../../wire/NotationUse";
  import type { Spelled } from "../../wire/Spelled";
  import { say } from "../../words/words";
  import { firstText, isUnused, symbolLine } from "./notations";
  import Symbol from "./Symbol.svelte";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    row: NotationRow;
    /** The language of the document, whose forms are shown. */
    language: string;
    /** Draws symbols as they print. */
    draw: (symbols: Spelled[]) => Promise<(string | null)[]>;
    /** Puts it in the text; without it there is no text to put it in. */
    oninsert?: () => void;
    /** Whether it is listed without a document: nothing can tell whether it is used. */
    alone?: boolean;
    /** Where else it is used: the name of a document open elsewhere. */
    usedIn?: string | null;
    onedit: () => void;
    onrename: () => void;
    onduplicate: () => void;
    ondelete: () => void;
    onmove: (direction: "up" | "down") => void;
    /** A click on one of its uses. */
    ongo: (use: NotationUse) => void;
    /** Takes the library file's version of this entry. Offered when it differs. */
    onupdate?: () => void;
    /** Writes this entry into the library file. Offered when the library lacks it or has another version. */
    onsend?: () => void;
  }
  let { row, language, draw, oninsert, alone = false, usedIn = null, onedit, onrename, onduplicate, ondelete, onmove, ongo, onupdate, onsend }: Props = $props();

  let showing = $state(false);
</script>

<article class="card entry" aria-label={row.entry.name}>
  <div class="head">
    <strong class="name">{row.entry.name}</strong>
    <span class="kind">{say(`notations.kind.${row.entry.kind}`)}</span>
    {#if !alone && isUnused(row)}<span class="badge" data-tip={say("notations.unusedHelp")}>{say("notations.unused")}</span>{/if}
    {#if usedIn}<span class="badge">{say("manager.usedIn", { name: usedIn })}</span>{/if}
    {#if row.differs}<span class="badge" data-tip={say("library.differsFromLibrary")}>{say("library.differsFromLibrary")}</span>{/if}
    {#if row.in_library === false}<span class="badge">{say("library.notInLibrary")}</span>{/if}
  </div>
  <p class="symbol">
    {#if row.entry.kind === "Notation"}<Symbol entry={row.entry} {language} {draw} />{:else}{symbolLine(row.entry, language)}{/if}
  </p>
  {#if firstText(row.entry.description, language)}<p class="line">{firstText(row.entry.description, language)}</p>{/if}
  <div class="row">
    {#if oninsert}<button type="button" onclick={oninsert}>{say("notations.insert")}</button>{/if}
    <button type="button" onclick={onedit}>{say("notations.edit")}</button>
    <span class="icons">
      <button type="button" class="quiet icon" aria-label={say("notations.rename")} data-tip={say("notations.rename")} onclick={onrename}><Icon name="rename" /></button>
      <button type="button" class="quiet icon" aria-label={say("notations.duplicate")} data-tip={say("notations.duplicate")} onclick={onduplicate}><Icon name="copy" /></button>
      <button type="button" class="quiet icon" aria-label={say("notations.delete")} data-tip={say("notations.delete")} onclick={ondelete}><Icon name="trash" /></button>
      <button type="button" class="quiet icon" aria-label={say("notations.up")} data-tip={say("notations.up")} onclick={() => onmove("up")}><Icon name="up" /></button>
      <button type="button" class="quiet icon" aria-label={say("notations.down")} data-tip={say("notations.down")} onclick={() => onmove("down")}><Icon name="down" /></button>
    </span>
    {#if row.differs && onupdate}<button type="button" onclick={onupdate}>{say("library.update")}</button>{/if}
    {#if onsend}<button type="button" onclick={onsend}>{say("library.send")}</button>{/if}
    {#if row.uses.length > 0}
      <button type="button" class="quiet uses-count" aria-expanded={showing} onclick={() => (showing = !showing)}>
        {say("notations.uses", { count: row.uses.length })}
      </button>
    {/if}
  </div>
  {#if showing}
    <ul class="uses">
      {#each row.uses as use, number (number)}
        <li><button type="button" class="link" onclick={() => ongo(use)}>{use.context}</button></li>
      {/each}
    </ul>
  {/if}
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
  .uses {
    margin: 0;
    padding: 2px 0 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    margin-top: 4px;
  }
  /* They go to the next line together, rather than the last arrow alone. */
  .icons {
    display: inline-flex;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
  }
  .uses-count {
    margin-left: auto;
    padding: 2px 6px;
    color: var(--ink-soft);
  }
</style>

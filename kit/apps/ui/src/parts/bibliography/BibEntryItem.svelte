<!--
  One work in the list: what it is, what it lacks, where it is cited, and what can be done
  with it. Small on purpose: the panel owns the state, this only draws a row.
-->
<script lang="ts">
  import type { CitationUse } from "../../wire/CitationUse";
  import type { BibEntryRow } from "../../wire/BibEntryRow";
  import { firstWords } from "../../library/summary";
  import { say } from "../../words/words";
  import { authorsLine, kindLabel, marksOf } from "./bibEntries";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    entry: BibEntryRow;
    oncite: () => void;
    onedit: () => void;
    onduplicate: () => void;
    ondelete: () => void;
    /** A click on one of its uses. */
    ongo: (use: CitationUse) => void;
    /** Takes the library's version of the entry (shown when it differs). */
    onupdate?: () => void;
    /** Writes this entry into the library (shown when the library lacks it or differs). */
    onsend?: () => void;
    /** A click on one of its keywords: filters the list by it. */
    onkeyword?: (keyword: string) => void;
  }
  let { entry, oncite, onedit, onduplicate, ondelete, ongo, onupdate, onsend, onkeyword }: Props = $props();

  let showing = $state(false);
  const marks = $derived(marksOf(entry));
</script>

<article class="card entry" aria-label={entry.key}>
  <div class="head">
    <strong class="key">{entry.key}</strong>
    <span class="kind">{kindLabel(entry.kind)}</span>
    {#if marks.uncited}<span class="badge" data-tip={say("bibliography.uncited")}>{say("bibliography.uncited")}</span>{/if}
    {#if entry.differs}<span class="badge warn">{say("library.differsFromLibrary")}</span>{/if}
    {#if entry.in_library === false}<span class="badge">{say("library.notInLibrary")}</span>{/if}
  </div>
  <p class="line">
    {authorsLine(entry, say("bibliography.and"), say("bibliography.etAl"))}{entry.year ? ` (${entry.year})` : ""}
  </p>
  <p class="title">{entry.title}{entry.container ? ` — ${entry.container}` : ""}</p>
  {#if entry.summary}<p class="line summary">{firstWords(entry.summary)}</p>{/if}
  {#if entry.keywords.length > 0}
    <p class="words">
      {#each entry.keywords as keyword (keyword)}
        <button type="button" class="chip" onclick={() => onkeyword?.(keyword)}>{keyword}</button>
      {/each}
    </p>
  {/if}
  {#if marks.missing.length > 0}
    <p class="badge warn missing">{say("bibliography.missing", { fields: marks.missing.join(", ") })}</p>
  {/if}
  <div class="row">
    <button type="button" onclick={oncite}>{say("bibliography.cite")}</button>
    <button type="button" onclick={onedit}>{say("bibliography.edit")}</button>
    <button type="button" class="quiet icon" aria-label={say("bibliography.duplicate")} data-tip={say("bibliography.duplicate")} onclick={onduplicate}><Icon name="copy" /></button>
    <button type="button" class="quiet icon" aria-label={say("bibliography.delete")} data-tip={say("bibliography.delete")} onclick={ondelete}><Icon name="trash" /></button>
    {#if entry.differs && onupdate}<button type="button" onclick={onupdate}>{say("library.update")}</button>{/if}
    {#if (entry.differs || entry.in_library === false) && onsend}<button type="button" onclick={onsend}>{say("library.send")}</button>{/if}
    {#if entry.uses.length > 0}
      <button type="button" class="quiet uses-count" aria-expanded={showing} onclick={() => (showing = !showing)}>
        {say("bibliography.uses", { count: entry.uses.length })}
      </button>
    {/if}
  </div>
  {#if showing}
    <ul class="uses">
      {#each entry.uses as use, number (number)}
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
  .title {
    overflow-wrap: anywhere;
  }
  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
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
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
  }
  .missing {
    align-self: flex-start;
    white-space: normal;
  }
  .uses-count {
    margin-left: auto;
    padding: 2px 6px;
    color: var(--ink-soft);
  }
</style>

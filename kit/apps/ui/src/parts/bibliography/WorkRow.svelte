<!--
  One work in the list: what it is, what it lacks, where it is cited, and what can be done
  with it. Small on purpose: the panel owns the state, this only draws a row.
-->
<script lang="ts">
  import type { CitationUse } from "../../wire/CitationUse";
  import type { Work } from "../../wire/Work";
  import { say } from "../../words/words";
  import { authorsLine, kindLabel, marksOf } from "./works";

  interface Props {
    work: Work;
    oncite: () => void;
    onedit: () => void;
    onduplicate: () => void;
    ondelete: () => void;
    /** A click on one of its uses. */
    ongo: (use: CitationUse) => void;
    /** Takes the library's version of the work (shown when it differs). */
    onupdate?: () => void;
    /** Writes this work into the library (shown when the library lacks it or differs). */
    onsend?: () => void;
    /** A click on one of its keywords: filters the list by it. */
    onkeyword?: (keyword: string) => void;
  }
  let { work, oncite, onedit, onduplicate, ondelete, ongo, onupdate, onsend, onkeyword }: Props = $props();

  let showing = $state(false);
  const marks = $derived(marksOf(work));
</script>

<article class="work" aria-label={work.key}>
  <div class="head">
    <strong class="key">{work.key}</strong>
    <span class="kind">{kindLabel(work.kind)}</span>
    {#if marks.uncited}<span class="mark" title={say("bibliography.uncited")}>{say("bibliography.uncited")}</span>{/if}
    {#if work.differs}<span class="mark warn">{say("library.differsFromLibrary")}</span>{/if}
    {#if work.in_library === false}<span class="mark">{say("library.notInLibrary")}</span>{/if}
  </div>
  <p class="line">
    {authorsLine(work, say("bibliography.and"), say("bibliography.etAl"))}{work.year ? ` (${work.year})` : ""}
  </p>
  <p class="title">{work.title}{work.container ? ` — ${work.container}` : ""}</p>
  {#if work.keywords.length > 0}
    <p class="words">
      {#each work.keywords as keyword (keyword)}
        <button type="button" class="word" onclick={() => onkeyword?.(keyword)}>{keyword}</button>
      {/each}
    </p>
  {/if}
  {#if marks.missing.length > 0}
    <p class="mark warn">{say("bibliography.missing", { fields: marks.missing.join(", ") })}</p>
  {/if}
  <div class="row">
    <button type="button" onclick={oncite}>{say("bibliography.cite")}</button>
    <button type="button" onclick={onedit}>{say("bibliography.edit")}</button>
    <button type="button" onclick={onduplicate}>{say("bibliography.duplicate")}</button>
    <button type="button" onclick={ondelete}>{say("bibliography.delete")}</button>
    {#if work.differs && onupdate}<button type="button" onclick={onupdate}>{say("library.update")}</button>{/if}
    {#if (work.differs || work.in_library === false) && onsend}<button type="button" onclick={onsend}>{say("library.send")}</button>{/if}
    {#if work.uses.length > 0}
      <button type="button" aria-expanded={showing} onclick={() => (showing = !showing)}>
        {say("bibliography.uses", { count: work.uses.length })}
      </button>
    {/if}
  </div>
  {#if showing}
    <ul class="uses">
      {#each work.uses as use, number (number)}
        <li><button type="button" onclick={() => ongo(use)}>{use.context}</button></li>
      {/each}
    </ul>
  {/if}
</article>

<style>
  .work {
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
  .title {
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
    align-self: flex-start;
  }
  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .word {
    border: 1px solid var(--line);
    border-radius: 10px;
    background: none;
    cursor: pointer;
    color: var(--ink);
    font: inherit;
    font-size: 11px;
    padding: 0 6px;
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

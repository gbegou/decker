<!--
  One work in the list: what it is, what it lacks, where it is cited, and what can be done
  with it. Small on purpose: the panel owns the state, this only draws a row.
-->
<script lang="ts">
  import type { CitationUse } from "../../wire/CitationUse";
  import type { Work } from "../../wire/Work";
  import { firstWords } from "../../library/summary";
  import { say } from "../../words/words";
  import { authorsLine, kindLabel, marksOf } from "./works";
  import Icon from "../../icons/Icon.svelte";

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

<article class="card work" aria-label={work.key}>
  <div class="head">
    <strong class="key">{work.key}</strong>
    <span class="kind">{kindLabel(work.kind)}</span>
    {#if marks.uncited}<span class="badge" data-tip={say("bibliography.uncited")}>{say("bibliography.uncited")}</span>{/if}
    {#if work.differs}<span class="badge warn">{say("library.differsFromLibrary")}</span>{/if}
    {#if work.in_library === false}<span class="badge">{say("library.notInLibrary")}</span>{/if}
  </div>
  <p class="line">
    {authorsLine(work, say("bibliography.and"), say("bibliography.etAl"))}{work.year ? ` (${work.year})` : ""}
  </p>
  <p class="title">{work.title}{work.container ? ` — ${work.container}` : ""}</p>
  {#if work.summary}<p class="line summary">{firstWords(work.summary)}</p>{/if}
  {#if work.keywords.length > 0}
    <p class="words">
      {#each work.keywords as keyword (keyword)}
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
    {#if work.differs && onupdate}<button type="button" onclick={onupdate}>{say("library.update")}</button>{/if}
    {#if (work.differs || work.in_library === false) && onsend}<button type="button" onclick={onsend}>{say("library.send")}</button>{/if}
    {#if work.uses.length > 0}
      <button type="button" class="quiet uses-count" aria-expanded={showing} onclick={() => (showing = !showing)}>
        {say("bibliography.uses", { count: work.uses.length })}
      </button>
    {/if}
  </div>
  {#if showing}
    <ul class="uses">
      {#each work.uses as use, number (number)}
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

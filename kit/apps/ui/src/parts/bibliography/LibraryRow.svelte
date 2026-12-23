<!--
  One work of the master library in the list: a summary with its keywords (which can be
  edited in place, written to the library file at once), whether the document has it, and
  what can be done with it: cite it, add it to the document, select it with others.
-->
<script lang="ts">
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { LibraryWork } from "../../wire/LibraryWork";
  import { firstWords } from "../../library/summary";
  import { say } from "../../words/words";
  import KeywordChips from "./KeywordChips.svelte";
  import { authorsLine, kindLabel } from "./works";

  interface Props {
    work: LibraryWork;
    known: KeywordCount[];
    selected: boolean;
    onselect: (on: boolean) => void;
    oncite: () => void;
    onadd: () => void;
    onkeywords: (keywords: string[]) => void;
  }
  let { work, known, selected, onselect, oncite, onadd, onkeywords }: Props = $props();
</script>

<article class="card work" aria-label={work.key}>
  <div class="head">
    <input type="checkbox" checked={selected} aria-label={say("library.select", { key: work.key })} onchange={(event) => onselect(event.currentTarget.checked)} />
    <strong class="key">{work.key}</strong>
    <span class="kind">{kindLabel(work.kind)}</span>
    {#if work.in_document}<span class="badge">{say("library.inDocument")}</span>{/if}
    {#if work.differs}<span class="badge warn">{say("library.differs")}</span>{/if}
  </div>
  <p class="line">{authorsLine(work, say("bibliography.and"), say("bibliography.etAl"))}{work.year ? ` (${work.year})` : ""}</p>
  <p class="title">{work.title}</p>
  {#if work.summary}<p class="line summary">{firstWords(work.summary)}</p>{/if}
  <KeywordChips items={work.keywords} {known} onchange={onkeywords} />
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

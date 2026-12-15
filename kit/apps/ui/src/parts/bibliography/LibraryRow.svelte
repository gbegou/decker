<!--
  One work of the master library in the list: a summary with its keywords (which can be
  edited in place, written to the library file at once), whether the document has it, and
  what can be done with it: cite it, add it to the document, select it with others.
-->
<script lang="ts">
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { LibraryWork } from "../../wire/LibraryWork";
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

<article class="work" aria-label={work.key}>
  <div class="head">
    <input type="checkbox" checked={selected} aria-label={say("library.select", { key: work.key })} onchange={(event) => onselect(event.currentTarget.checked)} />
    <strong class="key">{work.key}</strong>
    <span class="kind">{kindLabel(work.kind)}</span>
    {#if work.in_document}<span class="mark">{say("library.inDocument")}</span>{/if}
    {#if work.differs}<span class="mark warn">{say("library.differs")}</span>{/if}
  </div>
  <p class="line">{authorsLine(work, say("bibliography.and"), say("bibliography.etAl"))}{work.year ? ` (${work.year})` : ""}</p>
  <p class="title">{work.title}</p>
  <KeywordChips items={work.keywords} {known} onchange={onkeywords} />
  <div class="row">
    <button type="button" onclick={oncite}>{say("bibliography.cite")}</button>
    <button type="button" onclick={onadd}>{say("library.add")}</button>
  </div>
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
  }
</style>

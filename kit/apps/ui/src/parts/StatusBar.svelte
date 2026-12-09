<!-- The line at the bottom of the window: how long the document (or the presentation)
     is, whether it is saved, the zoom. -->
<script lang="ts">
  import { say } from "../words/words";

  /** What is open, as far as this bar is concerned: an open document or presentation. */
  interface Open {
    modified: boolean;
    refused: string | null;
  }

  interface Props {
    document: Open;
    /**
     * What is counted, first in the bar, each under a name (its `data-status`, which
     * tests read): the pages and words of a document, the slides of a presentation.
     */
    counts: { name: string; text: string }[];
    zoom: number;
  }
  let { document, counts, zoom }: Props = $props();
</script>

<div class="status">
  {#each counts as count}
    <span data-status={count.name}>{count.text}</span>
  {/each}
  <span data-status="saved" class:modified={document.modified}>
    {document.modified ? say("status.modified") : say("status.saved")}
  </span>
  {#if document.refused}
    <span class="refused" role="alert">{document.refused}</span>
  {/if}
  <span class="spring"></span>
  <span>{say("status.zoom", { percent: Math.round(zoom * 100) })}</span>
</div>

<style>
  .status {
    display: flex;
    gap: 16px;
    padding: 3px 12px;
    background: var(--panel);
    border-top: 1px solid var(--line);
    color: var(--ink-soft);
    font-size: 12px;
  }
  .modified {
    color: var(--warning);
  }
  .refused {
    color: var(--error);
  }
  .spring {
    flex: 1;
  }
</style>

<!-- The line at the bottom of the window: how long the document is, whether it is
     saved, the zoom. -->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    zoom: number;
  }
  let { document, zoom }: Props = $props();

  const pages = $derived(document.pages.length);
</script>

<div class="status">
  <span data-status="pages">{pages === 1 ? say("status.page") : say("status.pages", { count: pages })}</span>
  <span data-status="words">{document.counts.words === 1 ? say("status.word") : say("status.words", { count: document.counts.words })}</span>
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

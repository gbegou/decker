<!--
  How far many files or entries are, with a way to stop; then what became of them, until it is closed.
  It is above the entry, not over the window: the list can be used meanwhile.
-->
<script lang="ts">
  import { say } from "$ui/words/words";
  import type { Batch } from "./batch.svelte";

  interface Props {
    batch: Batch;
    /** Chooses the new entries in the list; not given when they are. */
    onselect: ((keys: string[]) => void) | null;
  }
  let { batch, onselect }: Props = $props();

  /** How many reasons are shown: a folder of damaged files would push the entry off the window. */
  const MOST = 5;
  const progress = $derived(batch.progress);
  const result = $derived(batch.result);
</script>

{#if progress}
  <div class="batch" role="group" aria-label={say("manager.batch")}>
    <p>{say(progress.name, { done: progress.done, count: progress.total })}</p>
    <progress value={progress.done} max={progress.total} aria-label={say("manager.batch")}></progress>
    <div class="tools"><button type="button" onclick={() => batch.stop()}>{say("manager.cancel")}</button></div>
  </div>
{:else if result}
  <div class="batch" role="status" aria-label={say("manager.batch.done")}>
    <ul>
      {#each result.lines as line, rank (rank)}<li>{line}</li>{/each}
    </ul>
    {#if result.failures.length > 0}
      <ul class="failed">
        {#each result.failures.slice(0, MOST) as failure, rank (rank)}<li>{failure}</li>{/each}
        {#if result.failures.length > MOST}<li>{say("manager.newKeys.more", { count: result.failures.length - MOST })}</li>{/if}
      </ul>
    {/if}
    <div class="tools">
      {#if onselect && result.added.length > 0}<button type="button" onclick={() => onselect(result.added)}>{say("manager.batch.select")}</button>{/if}
      <button type="button" onclick={() => (batch.result = null)}>{say("manager.close")}</button>
    </div>
  </div>
{/if}

<style>
  .batch {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-bottom: var(--space-5);
    padding: var(--space-4) var(--space-5);
    border-radius: var(--radius);
    background: var(--accent-soft);
    overflow-wrap: anywhere;
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
  ul {
    margin: 0;
    padding-left: 1.2em;
    line-height: 1.5;
  }
  .failed {
    color: var(--error);
  }
  .tools {
    display: flex;
    gap: var(--space-3);
  }
</style>

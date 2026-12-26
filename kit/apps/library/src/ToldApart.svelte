<!--
  After an entry whose key another one has: which key it got. The one that was there keeps its key,
  which is then the vaguer of the two; when nobody cites either, both can say which work they are.
-->
<script lang="ts">
  import { say } from "$ui/words/words";
  import type { Apart } from "./newKeys.svelte";

  interface Props {
    apart: Apart;
    onrename: () => void;
    onclose: () => void;
  }
  let { apart, onrename, onclose }: Props = $props();

  /** How many pairs are named: an import can bring many. */
  const MOST = 3;
</script>

<div class="apart" role="status" aria-label={say("manager.apart")}>
  {#each apart.pairs.slice(0, MOST) as [taken, key] (key)}
    <p>{say("manager.apart.pair", { taken, key })}</p>
  {/each}
  {#if apart.pairs.length > MOST}<p>{say("manager.apart.more", { count: apart.pairs.length - MOST })}</p>{/if}
  <div class="tools">
    {#if apart.free.length > 0}<button type="button" onclick={onrename}>{say("manager.renameBoth")}</button>{/if}
    <button type="button" onclick={onclose}>{say("manager.close")}</button>
  </div>
</div>

<style>
  .apart {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-bottom: var(--space-5);
    padding: var(--space-4) var(--space-5);
    border-radius: var(--radius);
    background: var(--accent-soft);
    overflow-wrap: anywhere;
  }
  .tools {
    display: flex;
    gap: var(--space-3);
  }
</style>

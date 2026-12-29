<!--
  The choice of an edition in a box that exports, with what the edition prints. The first one is what the document
  uses by itself.
-->
<script lang="ts">
  import { editionHint, editionName } from "../document/editions.svelte";
  import type { Edition } from "../wire/Edition";
  import { say } from "../words/words";

  interface Props {
    /** The editions, the one used by itself first. */
    editions: Edition[];
    /** The id of the one chosen; `null` for the first. */
    chosen: string | null;
  }
  let { editions, chosen = $bindable() }: Props = $props();
  const now = $derived(editions.find((one) => one.id === chosen) ?? editions[0]);
</script>

{#if now}
  <label class="row">
    <span>{say("edition.edition")}</span>
    <select data-field="edition" value={now.id} onchange={(event) => (chosen = event.currentTarget.value)} aria-describedby="edition-hint">
      {#each editions as edition}<option value={edition.id}>{editionName(edition)}</option>{/each}
    </select>
  </label>
  <p class="hint" id="edition-hint">{editionHint(now)}</p>
{/if}

<style>
  .row {
    display: grid;
    grid-template-columns: 130px 1fr;
    align-items: center;
    gap: 8px;
  }
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>

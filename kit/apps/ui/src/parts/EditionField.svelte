<!--
  The choice of an edition in a box that exports, with what the edition prints. The first one is what the document
  uses by itself.
-->
<script lang="ts">
  import { editionHint, editionName, isChoice } from "../document/editions.svelte";
  import type { Edition } from "../wire/Edition";
  import { say } from "../words/words";

  interface Props {
    /** The editions, the one used by itself first. */
    editions: Edition[];
    /** The id of the one chosen; `null` for the first. */
    chosen: string | null;
    /** Whether they are those of a presentation. */
    slides?: boolean;
  }
  let { editions, chosen = $bindable(), slides = false }: Props = $props();
  const now = $derived(editions.find((one) => one.id === chosen) ?? editions[0]);
  const hint = $derived(now && editionHint(now, slides));
</script>

{#if now && isChoice(editions)}
  <label class="row">
    <span>{say("edition.edition")}</span>
    <select data-field="edition" value={now.id} onchange={(event) => (chosen = event.currentTarget.value || null)} aria-describedby="edition-hint">
      {#each editions as edition}<option value={edition.id}>{editionName(edition, slides)}</option>{/each}
    </select>
  </label>
  {#if hint}<p class="hint" id="edition-hint">{hint}</p>{/if}
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  /* As wide as the names of the other fields of the PDF box. */
  .row > span {
    flex: none;
    width: 104px;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .row > select {
    flex: 1;
  }
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>

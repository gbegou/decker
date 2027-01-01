<!--
  The choice of an edition in a box that exports, with what the edition prints. The first one is what the document
  uses by itself.
-->
<script lang="ts">
  import { editionHint, editionName, isChoice, toHandOut } from "../document/editions.svelte";
  import type { Edition } from "../wire/Edition";
  import { say } from "../words/words";

  interface Props {
    /** The editions, the one used by itself first. */
    editions: Edition[];
    /** The id of the one chosen; `null` for the first. */
    chosen: string | null;
    /** Whether they are those of a presentation. */
    slides?: boolean;
    /** The ids of those to write a file each of, when that is chosen; `null` when one is. Left out where it can't be. */
    several?: string[] | null;
    /** What tells their files apart, in the same order. */
    copies?: readonly string[];
  }
  let { editions, chosen = $bindable(), slides = false, several = $bindable(), copies = [] }: Props = $props();

  /** The value of the choice of all of them: no id has a space. */
  const ALL = "all editions";
  const offersAll = $derived(several !== undefined);
  /** How the name of each file ends, after the one that will be asked. */
  const ends = $derived(copies.map((name) => `…${name && ` - ${name}`}.pdf`));

  /** Ticks an edition or not. They stay in the order of the list. */
  function tick(id: string, isOn: boolean): void {
    several = editions.map((one) => one.id).filter((one) => (one === id ? isOn : several?.includes(one)));
  }

  /** One edition is chosen, or all of them. */
  function choose(value: string): void {
    if (offersAll) several = value === ALL ? toHandOut(editions).map((one) => one.id) : null;
    if (value !== ALL) chosen = value || null;
  }
  const now = $derived(editions.find((one) => one.id === chosen) ?? editions[0]);
  const hint = $derived(now && editionHint(now, slides));
</script>

{#if now && isChoice(editions)}
  <label class="row">
    <span>{say("edition.edition")}</span>
    <select data-field="edition" value={several ? ALL : now.id} onchange={(event) => choose(event.currentTarget.value)} aria-describedby="edition-hint">
      {#each editions as edition}<option value={edition.id}>{editionName(edition, slides)}</option>{/each}
      {#if offersAll}<option value={ALL}>{say("edition.all")}</option>{/if}
    </select>
  </label>
  {#if several}
    <p class="hint" id="edition-hint">{say("edition.allHint")}</p>
    <div class="copies" role="group" aria-label={say("edition.copies")}>
      {#each editions as edition, rank}
        <label>
          <input type="checkbox" checked={several.includes(edition.id)} onchange={(event) => tick(edition.id, event.currentTarget.checked)} />
          <span>{editionName(edition, slides)}</span>
          <span class="end">{ends[rank]}</span>
        </label>
      {/each}
    </div>
    {#if several.length === 0}<p class="failure" role="alert">{say("edition.allNone")}</p>{/if}
  {:else if hint}<p class="hint" id="edition-hint">{hint}</p>{/if}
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
  .copies {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .copies label {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .end {
    margin-left: auto;
    color: var(--ink-soft);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>

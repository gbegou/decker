<!--
  Importing the definitions of a LaTeX preamble: the text is pasted or read from a `.tex`
  or `.sty` file, the host reads its macros and acronyms and says, for each, whether it is
  new, the same as an entry, in conflict with one, or cannot be converted. The person
  chooses which to take; a conflict replaces the old entry only if chosen.
-->
<script lang="ts">
  import type { ImportItem } from "../../wire/ImportItem";
  import type { MacroReview } from "../../wire/MacroReview";
  import { say } from "../../words/words";
  import { acceptable, itemsOf, takenAtFirst } from "./notations";

  interface Props {
    /** Reads the text of a preamble: what accepting each definition would do. */
    onread: (text: string) => Promise<MacroReview[]>;
    /** Adds the entries chosen. */
    onaccept: (items: ImportItem[]) => void;
    oncancel: () => void;
  }
  let { onread, onaccept, oncancel }: Props = $props();

  let pasted = $state("");
  let reviews: MacroReview[] | null = $state(null);
  let chosen: string[] = $state([]);
  let failed = $state("");
  let fileField: HTMLInputElement | undefined = $state();

  async function read(text: string): Promise<void> {
    try {
      const found = await onread(text);
      reviews = found;
      chosen = takenAtFirst(found);
      failed = "";
    } catch (error) {
      failed = String(error instanceof Error ? error.message : error);
    }
  }

  async function file(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const picked = input.files?.[0];
    input.value = "";
    if (picked) {
      pasted = await picked.text();
      await read(pasted);
    }
  }

  function toggle(name: string): void {
    chosen = chosen.includes(name) ? chosen.filter((one) => one !== name) : [...chosen, name];
  }

  const items = $derived(reviews ? itemsOf(reviews, chosen) : []);
</script>

<section class="import" aria-label={say("notations.importTitle")}>
  {#if reviews === null}
    <textarea bind:value={pasted} rows="8" spellcheck="false" aria-label={say("notations.importField")} placeholder={say("notations.importField")}></textarea>
    <div class="row">
      <button type="button" disabled={pasted.trim() === ""} onclick={() => void read(pasted)}>{say("notations.importRead")}</button>
      <button type="button" onclick={() => fileField?.click()}>{say("notations.importFile")}</button>
      <button type="button" onclick={oncancel}>{say("notations.cancel")}</button>
      <input bind:this={fileField} type="file" accept=".tex,.sty,.cls,.txt" hidden onchange={file} />
    </div>
  {:else}
    {#if reviews.length === 0}<p class="note">{say("notations.importNone")}</p>{/if}
    <ul class="reviews">
      {#each reviews as review (review.name)}
        <li class={review.status}>
          <label>
            <input
              type="checkbox"
              disabled={!acceptable(review)}
              checked={chosen.includes(review.name)}
              aria-label={review.name}
              onchange={() => toggle(review.name)}
            />
            <strong>{review.name}</strong>
            {#if review.arguments > 0}<span class="note">[{review.arguments}]</span>{/if}
            <span class="status">{say(`notations.status.${review.status}`)}</span>
          </label>
          <code>{review.body}</code>
          {#if review.typst}<code class="typst">{review.typst}</code>{/if}
          {#if review.reason}<span class="note">{review.reason}</span>{/if}
        </li>
      {/each}
    </ul>
    <div class="row">
      <button type="button" disabled={items.length === 0} onclick={() => onaccept(items)}>
        {say("notations.importAccept", { count: items.length })}
      </button>
      <button type="button" onclick={oncancel}>{say("notations.cancel")}</button>
    </div>
  {/if}
  {#if failed}<p class="note failed" role="alert">{failed}</p>{/if}
</section>

<style>
  .import {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  textarea {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font-family: ui-monospace, monospace;
    font-size: 12px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .reviews {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  li {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  li.CannotConvert {
    color: var(--ink-soft);
  }
  li.Conflict {
    border-color: var(--warning);
  }
  label {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  code {
    font-size: 11px;
    overflow-wrap: anywhere;
  }
  .status,
  .note {
    font-size: 11px;
    color: var(--ink-soft);
  }
  p {
    margin: 0;
  }
  .failed {
    color: var(--error);
  }
</style>

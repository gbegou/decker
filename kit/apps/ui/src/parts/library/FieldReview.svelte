<!--
  Values offered for an entry beside those it has: the record of a DOI, what an assistant
  proposes, another record of the same work. The person takes them one by one and may change them
  first; nothing that is there is replaced without a mark at its field.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Comparison } from "../../library/browse";
  import type { Spelled } from "../../wire/Spelled";
  import { known, say } from "../../words/words";
  import { fieldLabel, kindLabel } from "../bibliography/bibEntries";
  import SummaryText from "./SummaryText.svelte";

  interface Props {
    title: string;
    /** Who offers, when it is an assistant: shown under the title. */
    by?: string;
    /** Why, in the words of who offers. */
    why?: string;
    rows: Comparison[];
    /** The type that is offered, when it is another one. */
    kind?: { now: string; value: string } | null;
    /** The key that is offered, when it is another one. */
    key?: Comparison | null;
    /** What the button that takes says. */
    apply: string;
    /** What the button that takes nothing says. */
    leave: string;
    draw: (symbols: Spelled[]) => Promise<(string | null)[]>;
    onapply: (rows: Comparison[], kind: string | null, key: string | null) => void;
    onleave: () => void;
    children?: Snippet;
  }
  let { title, by = "", why = "", rows, kind = null, key = null, apply, leave, draw, onapply, onleave, children }: Props = $props();

  // The rows are the person's to change from here on.
  // svelte-ignore state_referenced_locally
  let mine = $state(rows.map((row) => ({ ...row })));
  // As above: a type is taken at first when the entry has none.
  // svelte-ignore state_referenced_locally
  let takeKind = $state(kind !== null && kind.now === "");
  // As above.
  // svelte-ignore state_referenced_locally
  let myKey = $state(key ? { ...key } : null);
  const chosenKey = $derived(myKey?.take ? myKey.value.trim() || null : null);
  const taken = $derived(mine.some((row) => row.take) || takeKind || chosenKey !== null);

  /** The name of a field: that of the form, or that of the fields only a library has. */
  function label(name: string): string {
    const id = `manager.field.${name}`;
    return known(id) ? say(id) : fieldLabel(name);
  }

  /** Whether a value needs more than a line. */
  const long = (row: Comparison): boolean => row.name === "comment" || row.value.length > 90;
</script>

<form class="review" aria-label={title} onsubmit={(event) => (event.preventDefault(), onapply($state.snapshot(mine), takeKind ? (kind?.value ?? null) : null, chosenKey))}>
  <h3>{title}</h3>
  {#if by}<p class="hint">{say("manager.compare.by", { by })}</p>{/if}
  {#if why}<p class="why">{why}</p>{/if}
  {@render children?.()}
  {#if mine.length === 0 && !kind && !key}
    <p class="hint">{say("manager.compare.same")}</p>
  {:else}
    <p class="hint">{say("manager.compare.hint")}</p>
  {/if}
  {#if kind}
    <div class="field">
      <label class="take"><input type="checkbox" bind:checked={takeKind} />{say("manager.compare.type")}</label>
      {#if kind.now}<p class="now"><span>{say("manager.compare.now")}</span>{kindLabel(kind.now)}</p>{/if}
      <p>{kindLabel(kind.value)}</p>
    </div>
  {/if}
  {#if myKey}
    <div class="field" class:off={!myKey.take}>
      <label class="take"
        ><input type="checkbox" bind:checked={myKey.take} aria-label={say("manager.compare.take", { field: say("manager.compare.key") })} />{say("manager.compare.key")}</label
      >
      {#if myKey.now}<p class="now"><span>{say("manager.compare.now")}</span>{myKey.now}</p>{/if}
      <input bind:value={myKey.value} aria-label={say("manager.compare.key")} oninput={() => myKey && (myKey.take = true)} />
    </div>
  {/if}
  {#each mine as row (row.name)}
    <div class="field" class:off={!row.take}>
      <label class="take"><input type="checkbox" bind:checked={row.take} aria-label={say("manager.compare.take", { field: label(row.name) })} />{label(row.name)}</label>
      {#if row.now}<p class="now"><span>{say("manager.compare.now")}</span>{row.now}</p>{/if}
      {#if long(row)}
        <textarea bind:value={row.value} rows={row.name === "comment" ? 9 : 3} aria-label={label(row.name)} oninput={() => (row.take = true)}></textarea>
        {#if row.name === "comment"}<div class="preview"><SummaryText text={row.value} {draw} /></div>{/if}
      {:else}
        <input bind:value={row.value} aria-label={label(row.name)} oninput={() => (row.take = true)} />
      {/if}
    </div>
  {/each}
  <div class="actions start">
    <button type="submit" class="main" disabled={!taken}>{apply}</button>
    <button type="button" onclick={onleave}>{leave}</button>
  </div>
</form>

<style>
  .review {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  h3 {
    font-size: var(--text-title);
  }
  .why {
    padding-left: var(--space-4);
    border-left: 3px solid var(--line);
    color: var(--ink-soft);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .field.off > input,
  .field.off > textarea,
  .field.off > .preview {
    background: transparent;
    color: var(--ink-soft);
  }
  .take {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-weight: 500;
  }
  .now {
    color: var(--ink-soft);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    max-height: 9em;
    overflow-y: auto;
  }
  .now span {
    margin-right: var(--space-3);
    padding: 0 5px;
    border-radius: 8px;
    background: var(--pressed);
    font-size: var(--text-tiny);
  }
  .preview {
    padding: var(--space-4) 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
</style>

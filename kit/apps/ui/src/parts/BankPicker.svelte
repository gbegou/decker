<!--
  The questions of another document, to choose the ones to copy: each with its heading, its tags and its points. Under
  them, how many are chosen and what they are worth. Then what did not come along as it was.

  A bank can be several documents of one folder: the list at the top goes from one to another.
-->
<script lang="ts">
  import { matching, pointsOf, type BankPicking } from "../document/bank.svelte";
  import { nameOf } from "../settings/settings";
  import type { Question } from "../wire/Question";
  import { say } from "../words/words";
  import { keepTab } from "./dialog";

  interface Props {
    picking: BankPicking;
    /** Called when the box closes, to give the pages the keyboard back. */
    onclose: () => void;
  }
  let { picking, onclose }: Props = $props();

  let typed = $state("");
  let chosen = $state.raw<ReadonlySet<number>>(new Set());
  const questions = $derived(picking.picker?.bank.questions ?? []);
  const shown = $derived(matching(questions, typed));
  const picked = $derived(questions.filter((one) => chosen.has(one.rank)));
  // The ranks are those of one bank.
  $effect(() => {
    void picking.picker?.path;
    chosen = new Set();
  });

  function toggle(rank: number): void {
    const after = new Set(chosen);
    if (!after.delete(rank)) after.add(rank);
    chosen = after;
  }

  function close(): void {
    picking.picker = null;
    onclose();
  }

  async function bring(): Promise<void> {
    await picking.bring([...chosen]);
    onclose();
  }

  /** What is said of a question under its words. */
  function about(one: Question): string {
    const points = one.points === null ? "" : say("bank.points", { count: one.points });
    return [one.section, one.tags.join(", "), points, one.has_solution ? "" : say("bank.noSolution")].filter(Boolean).join(" · ");
  }

  /** Nothing typed here reaches the window's shortcuts, and Tab stays in the box; Escape closes. */
  function keyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    keepTab(event.currentTarget as HTMLElement, event);
    if (event.key === "Escape") close();
  }

  /** Gives the keyboard to the field where a question is looked for. */
  function focus(field: HTMLInputElement): void {
    field.focus();
  }
</script>

{#if picking.picker}
  <div class="veil" role="presentation" onclick={close}>
    <div class="dialog box" role="dialog" aria-modal="true" aria-label={say("insertQuestions")} tabindex="-1" data-bank onclick={(event) => event.stopPropagation()} onkeydown={keyDown}>
      <header>
        <h2>{say("bank.title", { name: nameOf(picking.picker.path) })}</h2>
        {#if picking.picker.bank.beside.length > 1}
          <select aria-label={say("bank.document")} value={picking.picker.path} onchange={(event) => void picking.read(event.currentTarget.value)}>
            {#each picking.picker.bank.beside as path (path)}<option value={path}>{nameOf(path)}</option>{/each}
          </select>
        {/if}
        <button type="button" data-bank-other onclick={() => void picking.choose()}>{say("bank.other")}</button>
      </header>
      <input class="find" {@attach focus} bind:value={typed} placeholder={say("bank.search")} aria-label={say("bank.search")} spellcheck="false" />
      <div class="list">
        {#each shown as one (one.rank)}
          <label data-question={one.rank}>
            <input type="checkbox" checked={chosen.has(one.rank)} onchange={() => toggle(one.rank)} />
            <span class="words">{one.text}<small>{about(one)}</small></span>
          </label>
        {:else}
          <p class="hint">{say(questions.length === 0 ? "bank.empty" : "bank.nothing")}</p>
        {/each}
      </div>
      <footer>
        <p class="hint" role="status">{say("bank.chosen", { count: picked.length })}{pointsOf(picked) > 0 ? `, ${say("bank.points", { count: pointsOf(picked) })}` : ""}</p>
        <button type="button" onclick={close}>{say("bank.cancel")}</button>
        <button type="button" class="main" data-bank-bring disabled={picked.length === 0} onclick={() => void bring()}>{say("bank.bring")}</button>
      </footer>
    </div>
  </div>
{/if}
{#if picking.brought}
  <div class="toast" role="status" data-bank-brought>
    <div>
      {#if picking.brought.values.length > 0}<p>{say("bank.renamed", { names: picking.brought.values.map(([from, to]) => `${from} → ${to}`).join(", ") })}</p>{/if}
      {#if picking.brought.missing.length > 0}<p>{say("bank.missing", { names: picking.brought.missing.join(", ") })}</p>{/if}
      {#if picking.brought.notations.length > 0}<p>{say("reuse.notations", { names: picking.brought.notations.join(", ") })}</p>{/if}
      {#if picking.brought.definitions.length > 0}<p>{say("bank.definitions", { names: picking.brought.definitions.join(", ") })}</p>{/if}
    </div>
    <button type="button" onclick={() => (picking.brought = null)}>{say("news.close")}</button>
  </div>
{/if}

<style>
  .veil {
    align-items: center;
    padding-block: 24px;
  }
  .box {
    display: flex;
    flex-direction: column;
    width: min(680px, 94vw);
    max-height: 84vh;
    outline: none;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
  }
  footer {
    border-top: 1px solid var(--line);
  }
  h2,
  footer .hint {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .find {
    margin: 0 16px 8px;
  }
  .list {
    display: flex;
    flex-direction: column;
    padding: 0 8px 12px;
    overflow-y: auto;
  }
  .list .hint {
    padding: 12px 8px;
  }
  label {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 7px 8px;
    border-radius: var(--radius);
  }
  label:hover {
    background: var(--hover);
  }
  .words {
    flex: 1;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .toast p {
    margin: 2px 0;
  }
</style>

<!--
  The named values of the document (`values.toml`), under its notations: each with the number as it prints, how many
  times the document uses it, and a form to add and change one. "Insert" puts it at the caret as a formula.

  Every change goes through `document.changeValues`: one step of undo, and the formulas follow a new name.
-->
<script lang="ts">
  import type { DocumentCalls } from "../../document/calls";
  import Icon from "../../icons/Icon.svelte";
  import type { Value } from "../../wire/Value";
  import type { ValueChange } from "../../wire/ValueChange";
  import type { ValueRow } from "../../wire/ValueRow";
  import { say } from "../../words/words";
  import { amountOf, valueProblem } from "./values";
  import Symbol from "./Symbol.svelte";

  interface Props {
    document: DocumentCalls;
    /** Called after a click that goes to the pages. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  let rows = $state<ValueRow[]>([]);
  /** The value in the form, as it is typed, and the name it has in the file (`null` for a new one). */
  let editing = $state<{ old: string | null; name: string; amount: string; unit: string; digits: number | null; description: string } | null>(null);
  /** Why the last change could not be made. */
  let failed = $state("");

  $effect(() => {
    void document.revision;
    void document.values().then((now) => (rows = now));
  });

  const problem = $derived(editing && valueProblem(editing.name.trim(), rows.map((row) => row.value.name).filter((name) => name !== editing?.old)));

  function edit(value: Value | null): void {
    failed = "";
    editing = value
      ? { old: value.name, name: value.name, amount: String(value.value), unit: value.unit, digits: value.digits, description: value.description }
      : { old: null, name: "", amount: "", unit: "", digits: null, description: "" };
  }

  /** Makes a change; says whether it was done. */
  async function change(asked: ValueChange): Promise<boolean> {
    try {
      await document.changeValues(asked);
      failed = "";
      rows = await document.values();
      return true;
    } catch (error) {
      failed = String(error instanceof Error ? error.message : error);
      return false;
    }
  }

  async function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!editing || problem || editing.amount.trim() === "") return;
    const { old, name, amount, unit, digits, description } = editing;
    const value = { name: name.trim(), value: amountOf(amount), unit: unit.trim(), digits: digits || null, description: description.trim() };
    if (await change({ type: "Put", value: { old, value } })) editing = null;
  }

  function insert(name: string): void {
    document.putInline([{ kind: { type: "Math", value: { source: `val.${name}` } }, revision: null, comments: [] }]);
    onwent?.();
  }
</script>

<section aria-label={say("values.title")}>
  <h3>{say("values.title")}</h3>
  <p class="note">{say("values.hint")}</p>
  <div class="row"><button type="button" onclick={() => edit(null)}>{say("values.new")}</button></div>
  {#if editing}
    <form class="card" aria-label={say(editing.old === null ? "values.new" : "values.edit")} onsubmit={save}>
      <label><span>{say("notations.name")}</span><input bind:value={editing.name} aria-invalid={problem !== null && editing.name !== ""} spellcheck="false" /></label>
      {#if problem && editing.name !== ""}<p class="note warn">{say(problem === "form" ? "values.nameForm" : "notations.nameTaken")}</p>{/if}
      {#if editing.old !== null && editing.name.trim() !== editing.old}<p class="note">{say("values.renameNote")}</p>{/if}
      <label><span>{say("values.value")}</span><input bind:value={editing.amount} spellcheck="false" /></label>
      <label><span>{say("values.unit")}</span><input bind:value={editing.unit} placeholder={say("values.unitExample")} spellcheck="false" /></label>
      <label><span>{say("values.digits")}</span><input type="number" min="1" max="15" bind:value={editing.digits} /></label>
      <label><span>{say("notations.description")}</span><input bind:value={editing.description} /></label>
      <div class="row">
        <button type="submit" class="main" disabled={problem !== null || editing.amount.trim() === ""}>{say("notations.save")}</button>
        <button type="button" onclick={() => (editing = null)}>{say("notations.cancel")}</button>
      </div>
    </form>
  {/if}
  {#if failed}<p class="note warn" role="alert">{failed}</p>{/if}
  {#each rows as { value, formula, uses } (value.name)}
    <article class="card" aria-label={value.name}>
      <div class="row head">
        <strong>{value.name}</strong>
        <Symbol entry={{ symbol: [{ language: "", typst: formula, latex: "" }], arguments: 0 }} draw={(symbols) => document.drawSymbols(symbols)} />
        <span class="note">{uses > 0 ? say("notations.uses", { count: uses }) : say("notations.unused")}</span>
      </div>
      {#if value.description}<p class="note">{value.description}</p>{/if}
      <div class="row">
        <button type="button" onclick={() => insert(value.name)}>{say("notations.insert")}</button>
        <button type="button" onclick={() => edit(value)}>{say("notations.edit")}</button>
        <button type="button" class="quiet icon" aria-label={say("notations.delete")} data-tip={say("notations.delete")} onclick={() => void change({ type: "Remove", value: { name: value.name } })}><Icon name="trash" /></button>
      </div>
    </article>
  {/each}
</section>

<style>
  section,
  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  form {
    padding: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
  label > input {
    font-size: var(--text);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .head {
    gap: 10px;
  }
  .note {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .note.warn {
    color: var(--error);
  }
</style>

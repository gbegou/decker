<!--
  The named values of the document (`values.toml`), under its notations: each with the number as it prints, how many
  times the document uses it, and a form to add and change one. "Insert" puts it at the caret as a formula.

  A variant (`values-B.toml`) has other numbers for the same names: a list chooses whose are shown, and there only the
  number is asked for.

  Every change goes through `document.changeValues`: one step of undo, and the formulas follow a new name.
-->
<script lang="ts">
  import type { DocumentCalls } from "../../document/calls";
  import Icon from "../../icons/Icon.svelte";
  import type { Value } from "../../wire/Value";
  import type { ValueChange } from "../../wire/ValueChange";
  import type { ValueRow } from "../../wire/ValueRow";
  import { say, told } from "../../words/words";
  import { amountOf, computeOf, valueProblem, variantOf } from "./values";
  import Symbol from "./Symbol.svelte";

  interface Props {
    document: DocumentCalls;
    /** Called after a click that goes to the pages. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  let rows = $state<ValueRow[]>([]);
  /** The files of values, and the one shown; `null` for `values.toml`. */
  let files = $state<string[]>([]);
  let file = $state<string | null>(null);
  /** The value in the form, as it is typed, and the name it has in the file (`null` for a new one). */
  let editing = $state<{ old: string | null; name: string; amount: string; unit: string; digits: number | null; description: string } | null>(null);
  /** Why the last change could not be made. */
  let failed = $state("");

  $effect(() => {
    void document.revision;
    void read(file);
  });

  /** Reads the values of a file, or the first ones when that file is gone. */
  async function read(of: string | null): Promise<void> {
    const now = (await document.values(of)) ?? (await document.values());
    if (!now || of !== file) return;
    ({ rows, files } = now);
    file = now.file === files[0] || now.file === "values.toml" ? null : now.file;
  }

  /** Shows the values of another file. */
  function show(chosen: string): void {
    editing = null;
    failed = "";
    file = chosen === "values.toml" ? null : chosen;
  }

  const problem = $derived(editing && valueProblem(editing.name.trim(), rows.map((row) => row.value.name).filter((name) => name !== editing?.old)));

  function edit(value: Value | null): void {
    failed = "";
    editing = value
      ? { old: value.name, name: value.name, amount: value.compute ? `= ${value.compute}` : String(value.value), unit: value.unit, digits: value.digits, description: value.description }
      : { old: null, name: "", amount: "", unit: "", digits: null, description: "" };
  }

  /** Makes a change; says whether it was done. */
  async function change(asked: ValueChange): Promise<boolean> {
    try {
      await document.changeValues(asked, file);
      failed = "";
      await read(file);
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
    const compute = computeOf(amount);
    const value = { name: name.trim(), value: compute ? 0 : amountOf(amount), compute, unit: unit.trim(), digits: digits || null, description: description.trim() };
    if (await change({ type: "Put", value: { old, value } })) editing = null;
  }

  /** Makes a variant and shows its values, which are those of the document until some are changed. */
  async function addVariant(): Promise<void> {
    const before = files;
    if (!(await change({ type: "NewVariant" }))) return;
    const made = files.find((one) => one !== "values.toml" && !before.includes(one));
    if (made) show(made);
  }

  function insert(name: string): void {
    document.putInline([{ kind: { type: "Math", value: { source: `val.${name}` } }, revision: null, comments: [] }]);
    onwent?.();
  }
</script>

<section aria-label={say("values.title")}>
  <h3>{say("values.title")}</h3>
  <p class="note">{say("values.hint")}</p>
  <div class="row">
    {#if file === null}<button type="button" onclick={() => edit(null)}>{say("values.new")}</button>{/if}
    <button type="button" onclick={() => void addVariant()}>{say("values.newVariant")}</button>
    {#if files.length > 1}
      <select aria-label={say("values.variant")} value={file ?? "values.toml"} onchange={(event) => show(event.currentTarget.value)}>
        {#each files as one}<option value={one}>{variantOf(one) === null ? say("values.first") : say("values.variantOf", { letter: variantOf(one) ?? "" })}</option>{/each}
      </select>
    {/if}
  </div>
  {#if file !== null}<p class="note">{say("values.variantHint")}</p>{/if}
  {#if editing}
    <form class="card" aria-label={say(editing.old === null ? "values.new" : "values.edit")} onsubmit={save}>
      {#if file === null}
      <label><span>{say("notations.name")}</span><input bind:value={editing.name} aria-invalid={problem !== null && editing.name !== ""} spellcheck="false" /></label>
      {#if problem && editing.name !== ""}<p class="note warn">{say(problem === "form" ? "values.nameForm" : "notations.nameTaken")}</p>{/if}
      {#if editing.old !== null && editing.name.trim() !== editing.old}<p class="note">{say("values.renameNote")}</p>{/if}
      {:else}
        <strong>{editing.name}</strong>
      {/if}
      <label><span>{say("values.value")}</span><input bind:value={editing.amount} spellcheck="false" /></label>
      {#if file === null}
      <p class="note">{say("values.computeHint")}</p>
      <label><span>{say("values.unit")}</span><input bind:value={editing.unit} placeholder={say("values.unitExample")} spellcheck="false" /></label>
      <label><span>{say("values.digits")}</span><input type="number" min="1" max="15" bind:value={editing.digits} /></label>
      <label><span>{say("notations.description")}</span><input bind:value={editing.description} /></label>
      {/if}
      <div class="row">
        <button type="submit" class="main" disabled={problem !== null || editing.amount.trim() === ""}>{say("notations.save")}</button>
        <button type="button" onclick={() => (editing = null)}>{say("notations.cancel")}</button>
      </div>
    </form>
  {/if}
  {#if failed}<p class="note warn" role="alert">{told(failed)}</p>{/if}
  {#each rows as { value, formula, uses, as_usual } (value.name)}
    <article class="card" aria-label={value.name}>
      <div class="row head">
        <strong>{value.name}</strong>
        <Symbol entry={{ symbol: [{ language: "", typst: formula, latex: "" }], arguments: 0 }} draw={(symbols) => document.drawSymbols(symbols)} />
        <span class="note">{uses > 0 ? say("notations.uses", { count: uses }) : say("notations.unused")}</span>
      </div>
      {#if value.compute}<p class="note">{say("values.computed", { how: value.compute })}</p>{/if}
      {#if value.description}<p class="note">{value.description}</p>{/if}
      {#if as_usual}<p class="note">{say("values.asUsual")}</p>{/if}
      <div class="row">
        <button type="button" onclick={() => insert(value.name)}>{say("notations.insert")}</button>
        <button type="button" onclick={() => edit(value)}>{say("notations.edit")}</button>
        {#if file === null}
        <button type="button" class="quiet icon" aria-label={say("notations.delete")} data-tip={say("notations.delete")} onclick={() => void change({ type: "Remove", value: { name: value.name } })}><Icon name="trash" /></button>
        {:else if !as_usual && !value.compute}
          <button type="button" class="quiet" onclick={() => void change({ type: "Remove", value: { name: value.name } })}>{say("values.reset")}</button>
        {/if}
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

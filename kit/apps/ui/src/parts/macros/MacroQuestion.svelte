<!--
  What a macro asks the person (`decker.ask` in Python): a form with a control for each field, in the Macros panel.
  The macro waits until Continue or Cancel is chosen.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { Macros } from "../../macros/macros.svelte";
  import { answered, started, type Typed } from "../../macros/form";
  import type { MacroForm } from "../../wire/MacroForm";
  import { say } from "../../words/words";

  interface Props {
    macros: Macros;
    form: MacroForm;
  }
  let { macros, form }: Props = $props();

  /** A list longer than this has a field to look in it. */
  const LONG = 8;

  // Each question has a form of its own (`#key` in MacroPanel): this one stays the same.
  const typed: Typed[] = $state(untrack(() => started(form)));
  let looked = $state(untrack(() => form.fields.map(() => "")));

  /** Whether an option has the words looked for. */
  function matches(rank: number, option: { name: string; about: string }): boolean {
    const text = `${option.name} ${option.about}`.toLowerCase();
    return looked[rank]!.toLowerCase().split(/\s+/).every((word) => text.includes(word));
  }

  /** Checks an option of a list, or takes the check away. */
  function toggle(entry: Typed, option: number): void {
    const { chosen } = entry;
    entry.chosen = chosen.includes(option) ? chosen.filter((one) => one !== option) : [...chosen, option].sort((a, b) => a - b);
  }

  /** Asks for the path of a field, as the app asks for its own files. */
  async function choose(entry: Typed, of: "Document" | "NewDocument" | "Folder"): Promise<void> {
    entry.text = (await macros.choosePath(of)) ?? entry.text;
  }

  /** Gives the keyboard to the first field. */
  function first(element: HTMLElement): void {
    element.querySelector<HTMLElement>("input, select")?.focus();
  }
</script>

<form
  class="ask"
  aria-label={form.title}
  data-macro-asks
  {@attach first}
  onsubmit={(event) => {
    event.preventDefault();
    void macros.answer(answered(form, typed));
  }}
>
  <h3>{form.title}</h3>
  {#each form.fields as field, rank}
    {@const { kind } = field}
    {@const entry = typed[rank]!}
    {#if kind.type === "Check"}
      <label class="check"><input type="checkbox" bind:checked={entry.checked} /> {field.label}</label>
    {:else if kind.type === "Choice" && kind.value.several}
      <fieldset>
        <legend>{field.label}</legend>
        {#if kind.value.options.length > LONG}
          <input bind:value={looked[rank]} placeholder={say("macros.find")} aria-label={say("macros.find")} spellcheck="false" />
        {/if}
        <div class="options">
          {#each kind.value.options as option, at}
            {#if matches(rank, option)}
              <label class="check">
                <input type="checkbox" checked={entry.chosen.includes(at)} onchange={() => toggle(entry, at)} />
                <span>{option.name}{#if option.about}<small>{option.about}</small>{/if}</span>
              </label>
            {/if}
          {/each}
        </div>
      </fieldset>
    {:else}
      <label>
        {field.label}
        {#if kind.type === "Choice"}
          <select value={entry.chosen[0]} onchange={(event) => (entry.chosen = [Number(event.currentTarget.value)])}>
            {#each kind.value.options as option, at}<option value={at}>{option.name}</option>{/each}
          </select>
        {:else if kind.type === "Number"}
          <input
            type="number"
            required
            bind:value={entry.number}
            min={kind.value.least ?? undefined}
            max={kind.value.most ?? undefined}
            step={kind.value.whole ? 1 : "any"}
          />
        {:else if kind.type === "Path"}
          <span class="path">
            <input required bind:value={entry.text} spellcheck="false" />
            <button type="button" onclick={() => void choose(entry, kind.value.of)}>{say("macros.browse")}</button>
          </span>
        {:else}
          <input required={!kind.value.may_be_empty} bind:value={entry.text} />
        {/if}
      </label>
    {/if}
    {#if field.help}<p class="help">{field.help}</p>{/if}
  {/each}
  <div class="actions">
    <button type="button" onclick={() => void macros.answer(null)}>{say("macros.cancel")}</button>
    <button type="submit" class="main">{say("macros.continue")}</button>
  </div>
</form>

<style>
  .ask {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    margin-block: 10px;
    padding: 10px;
    border: 1px solid var(--accent);
    border-radius: var(--radius);
  }
  h3 {
    margin: 0;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .check {
    flex-direction: row;
    align-items: baseline;
    gap: 8px;
  }
  .check span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .options {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 320px;
    overflow-y: auto;
  }
  .path {
    display: flex;
    gap: 6px;
  }
  .path input {
    flex: 1;
    min-width: 0;
  }
  small {
    display: block;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .help {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>

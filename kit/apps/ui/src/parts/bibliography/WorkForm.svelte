<!--
  The form of one work: its kind, its key and its fields, as BibTeX has them.

  The fields shown are those the kind usually has (required ones marked); a field the
  work has that the kind does not list is shown below them, and a field can be added by
  name. Changing the key renames the work: the citations of the old key follow.
-->
<script lang="ts">
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { WorkEdit } from "../../wire/WorkEdit";
  import { say } from "../../words/words";
  import KeywordChips from "./KeywordChips.svelte";
  import { joinKeywords, separatorOf } from "./keywords";
  import {
    ENTRY_TYPES,
    fieldLabel,
    formFields,
    isRequired,
    isUsableKey,
    kindLabel,
    suggestKey,
    valueOf,
    withField,
    withKind,
  } from "./works";

  interface Props {
    /** The work being edited; the form works on a copy and gives it back on save. */
    work: WorkEdit;
    /** The key the work has in the file; `null` for a new work. */
    old: string | null;
    /** The keys of the other works, so that a suggested key is a free one. */
    taken: string[];
    /** The keywords the work has now, as the Rust side read them. */
    keywords?: string[];
    /** Every keyword in use in the document and the library, for suggestions. */
    known?: KeywordCount[];
    /** What the file puts between keywords, for a work that has fewer than two. */
    separator?: string;
    onsave: (work: WorkEdit) => void;
    oncancel: () => void;
  }
  let { work, old, taken, keywords = [], known = [], separator = ", ", onsave, oncancel }: Props = $props();

  /** The keywords being edited as chips. */
  // The form starts from the keywords it is given and is then its own, like `edit`.
  // svelte-ignore state_referenced_locally
  let chips = $state([...keywords]);

  /** What is being typed: a copy of the work. */
  // The form starts from the work it is given and is then its own: that is the point.
  // svelte-ignore state_referenced_locally
  let edit = $state(structuredClone($state.snapshot(work)));
  /** The name of a field being added. */
  let extra = $state("");

  /** The fields of the kind, then the others the work has. */
  const names = $derived(
    [
      ...formFields(edit.kind),
      ...edit.fields.map((field) => field.name).filter((name) => !formFields(edit.kind).includes(name)),
    ].filter((name) => name !== "keywords"),
  );
  const usable = $derived(isUsableKey(edit.key.trim()) && !taken.includes(edit.key.trim()));

  function set(name: string, value: string): void {
    edit = withField(edit, name, value);
  }

  function addField(): void {
    const name = extra.trim().toLowerCase();
    if (name !== "" && !names.includes(name)) edit = withField(edit, name, "");
    extra = "";
  }

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    if (!usable) return;
    // The keywords are written with the separator the work (or else the file) uses.
    const joiner = separatorOf(valueOf(work, "keywords")) ?? separator;
    const unchanged = chips.join("\u0000") === keywords.join("\u0000");
    const done = unchanged ? edit : withField(edit, "keywords", joinKeywords(chips, joiner));
    onsave({ ...done, key: edit.key.trim() });
  }
</script>

<form class="work-form" onsubmit={submit} aria-label={say(old === null ? "bibliography.new" : "bibliography.edit")}>
  <label>
    <span>{say("bibliography.kind")}</span>
    <select value={edit.kind} onchange={(event) => (edit = withKind(edit, event.currentTarget.value))}>
      {#each ENTRY_TYPES as type (type.name)}
        <option value={type.name}>{kindLabel(type.name)}</option>
      {/each}
    </select>
  </label>
  <label>
    <span>{say("bibliography.key")}</span>
    <span class="key">
      <input bind:value={edit.key} aria-invalid={!usable} spellcheck="false" />
      <button type="button" onclick={() => (edit.key = suggestKey(edit, taken.filter((key) => key !== old)))}>
        {say("bibliography.suggestKey")}
      </button>
    </span>
  </label>
  {#if old !== null && edit.key.trim() !== old}
    <p class="note">{say("bibliography.keyNote")}</p>
  {/if}
  {#each names as name (name)}
    <label>
      <span>{fieldLabel(name)}{isRequired(edit.kind, name) ? " *" : ""}</span>
      <input value={valueOf(edit, name)} oninput={(event) => set(name, event.currentTarget.value)} />
    </label>
  {/each}
  <KeywordChips items={chips} {known} onchange={(items) => (chips = items)} />
  <div class="more">
    <input bind:value={extra} aria-label={say("bibliography.fieldName")} placeholder={say("bibliography.fieldName")} />
    <button type="button" onclick={addField}>{say("bibliography.addField")}</button>
  </div>
  <div class="row">
    <button type="submit" disabled={!usable}>{say("bibliography.save")}</button>
    <button type="button" onclick={oncancel}>{say("bibliography.cancel")}</button>
  </div>
</form>

<style>
  .work-form {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 11px;
    color: var(--ink-soft);
  }
  .key,
  .more,
  .row {
    display: flex;
    gap: 6px;
  }
  .key input,
  .more input {
    flex: 1;
    min-width: 0;
  }
  input,
  select {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
  input[aria-invalid="true"] {
    border-color: var(--error);
  }
  .note {
    margin: 0;
    color: var(--ink-soft);
    font-size: 11px;
  }
</style>

<!--
  The form of one entry: its kind, its key and its fields, as BibTeX has them.

  The fields shown are those the kind usually has (required ones marked); a field the
  entry has that the kind does not list is shown below them, and a field can be added by
  name. Changing the key renames the entry: the citations of the old key follow.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { KeywordCount } from "../../wire/KeywordCount";
  import type { BibEntryEdit } from "../../wire/BibEntryEdit";
  import { say } from "../../words/words";
  import WrappedField from "../WrappedField.svelte";
  import KeywordChips from "./KeywordChips.svelte";
  import { joinKeywords, separatorOf } from "./keywords";
  import {
    ENTRY_TYPES,
    fieldLabel,
    formFields,
    isRequired,
    isUsableKey,
    kindLabel,
    valueOf,
    withField,
    withKind,
  } from "./bibEntries";

  interface Props {
    /** The entry being edited; the form works on a copy and gives it back on save. */
    entry: BibEntryEdit;
    /** The key the entry has in the file; `null` for a new entry. */
    old: string | null;
    /** The keys of the other entries, which this one cannot have. */
    taken: string[];
    /** The keywords the entry has now, as the Rust side read them. */
    keywords?: string[];
    /** Every keyword in use in the document and the library, for suggestions. */
    known?: KeywordCount[];
    /** What the file puts between keywords, for an entry that has fewer than two. */
    separator?: string;
    /** Gives the key of the person's pattern for what the form holds. */
    makeKey: (entry: BibEntryEdit) => Promise<string>;
    /** What a new key means for the citations. */
    keyNote?: string;
    /** Whether the key may be left empty: whoever saves makes one. */
    makesKey?: boolean;
    /** The fields that are edited elsewhere (the summary, in decker Library). */
    hidden?: string[];
    onsave: (entry: BibEntryEdit) => void;
    oncancel: () => void;
  }
  let { entry, old, taken, keywords = [], known = [], separator = ", ", makeKey, keyNote = say("bibliography.keyNote"), makesKey = false, hidden = [], onsave, oncancel }: Props = $props();

  /** The keywords being edited as chips. */
  // The form starts from the keywords it is given and is then its own, like `edit`.
  // svelte-ignore state_referenced_locally
  let chips = $state([...keywords]);

  /** What is being typed: a copy of the entry. */
  // The form starts from the entry it is given and is then its own: that is the point.
  // svelte-ignore state_referenced_locally
  let edit = $state(structuredClone($state.snapshot(entry)));
  /** The name of a field being added. */
  let extra = $state("");

  /** The fields of the kind, then the others the entry has. */
  const names = $derived(
    [
      ...formFields(edit.kind),
      ...edit.fields.map((field) => field.name).filter((name) => !formFields(edit.kind).includes(name)),
    ].filter((name) => name !== "keywords" && !hidden.includes(name)),
  );
  const usable = $derived(
    edit.key.trim() === "" ? makesKey : isUsableKey(edit.key.trim()) && !taken.includes(edit.key.trim()),
  );

  /** Whether a field needs several lines: a line would lose the ends of those it has. */
  const isLong = (name: string): boolean => ["abstract", "comment", "annotation", "annote", "review"].includes(name) || valueOf(entry, name).includes("\n");

  /** What is in the form now, as one text: to tell whether anything was typed in it. */
  const written = (): string => JSON.stringify([$state.snapshot(edit), $state.snapshot(chips)]);
  const atFirst = written();

  /** Whether the form holds something that closing it would lose. */
  export function changed(): boolean {
    return written() !== atFirst;
  }

  // The keyboard goes where the first thing is to be typed.
  let keyField: HTMLInputElement | undefined = $state();
  onMount(() => keyField?.focus());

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
    // The keywords are written with the separator the entry (or else the file) uses.
    const joiner = separatorOf(valueOf(entry, "keywords")) ?? separator;
    const unchanged = chips.join("\u0000") === keywords.join("\u0000");
    const done = unchanged ? edit : withField(edit, "keywords", joinKeywords(chips, joiner));
    onsave({ ...done, key: edit.key.trim() });
  }

  /** The fields that are often longer than the form is wide. */
  const WRAPPED = ["author", "booktitle", "editor", "journal", "publisher", "title", "url"];
</script>

<form class="card bib-entry-form" onsubmit={submit} aria-label={say(old === null ? "bibliography.new" : "bibliography.edit")}>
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
      <input bind:this={keyField} bind:value={edit.key} aria-invalid={!usable} spellcheck="false" placeholder={makesKey ? say("bibliography.keyMade") : ""} />
      <button type="button" onclick={async () => (edit.key = await makeKey($state.snapshot(edit)))}>
        {say("bibliography.suggestKey")}
      </button>
    </span>
  </label>
  {#if old !== null && edit.key.trim() !== old}
    <p class="note">{keyNote}</p>
  {/if}
  {#each names as name (name)}
    <label>
      <span>{fieldLabel(name)}{isRequired(edit.kind, name) ? " *" : ""}</span>
      {#if isLong(name)}
        <textarea rows="4" value={valueOf(edit, name)} oninput={(event) => set(name, event.currentTarget.value)}></textarea>
      {:else if WRAPPED.includes(name)}
        <WrappedField long={valueOf(edit, name)} value={valueOf(edit, name)} oninput={(event) => set(name, event.currentTarget.value)} />
      {:else}
        <input value={valueOf(edit, name)} oninput={(event) => set(name, event.currentTarget.value)} />
      {/if}
    </label>
  {/each}
  <KeywordChips items={chips} {known} onchange={(items) => (chips = items)} />
  <div class="more">
    <input bind:value={extra} aria-label={say("bibliography.fieldName")} placeholder={say("bibliography.fieldName")} />
    <button type="button" onclick={addField}>{say("bibliography.addField")}</button>
  </div>
  <div class="row form-end">
    <button type="submit" class="main" disabled={!usable}>{say("bibliography.save")}</button>
    <button type="button" onclick={oncancel}>{say("bibliography.cancel")}</button>
  </div>
</form>

<style>
  .bib-entry-form {
    gap: 10px;
    padding: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--text-small);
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
  .note {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  label > select,
  label > :global(textarea),
  label > input {
    font-size: var(--text);
  }
</style>

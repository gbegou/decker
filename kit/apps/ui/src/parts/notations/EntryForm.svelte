<!--
  The form of one entry: a notation (its symbol in Typst and LaTeX, its arguments, what it
  stands for, its units), or an acronym or abbreviation (its short and long forms).

  Changing the name renames the entry: its uses in formulas and text follow. The preview
  shows the symbol's source: the host cannot typeset a snippet of a formula on its own yet.
-->
<script lang="ts">
  import type { EntryEdit } from "../../wire/EntryEdit";
  import type { EntryKind } from "../../wire/EntryKind";
  import type { GroupRow } from "../../wire/GroupRow";
  import { say } from "../../words/words";
  import { complete, emptyEntry, isWord, nameProblem, tagsOf } from "./notations";

  interface Props {
    /** The entry being edited; the form works on a copy and gives it back on save. */
    entry: EntryEdit;
    /** The name the entry has in the file; `null` for a new one. */
    old: string | null;
    /** The names of the other entries. */
    taken: string[];
    groups: GroupRow[];
    styles: string[];
    onsave: (entry: EntryEdit) => void;
    oncancel: () => void;
  }
  let { entry, old, taken, groups, styles, onsave, oncancel }: Props = $props();

  const KINDS: EntryKind[] = ["Notation", "Acronym", "Abbreviation"];

  // The form starts from the entry it is given and is then its own: that is the point.
  // svelte-ignore state_referenced_locally
  let edit = $state({ ...emptyEntry(), ...structuredClone($state.snapshot(entry)) });
  // svelte-ignore state_referenced_locally
  let tags = $state(entry.tags.join(", "));

  const problem = $derived(nameProblem(edit.name, taken));
  const ready = $derived(problem === null && complete(edit));
  const word = $derived(isWord(edit.kind));

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    if (ready) onsave({ ...edit, name: edit.name.trim(), tags: tagsOf(tags) });
  }
</script>

<form class="entry-form" onsubmit={submit} aria-label={say(old === null ? "notations.new" : "notations.edit")}>
  <label>
    <span>{say("notations.kindLabel")}</span>
    <select bind:value={edit.kind} disabled={old !== null}>
      {#each KINDS as kind (kind)}
        <option value={kind}>{say(`notations.kind.${kind}`)}</option>
      {/each}
    </select>
  </label>
  <label>
    <span>{say("notations.name")}</span>
    <input bind:value={edit.name} aria-invalid={problem !== null && edit.name !== ""} spellcheck="false" />
  </label>
  {#if problem === "form"}<p class="note warn">{say("notations.nameForm")}</p>{/if}
  {#if problem === "taken"}<p class="note warn">{say("notations.nameTaken")}</p>{/if}
  {#if old !== null && edit.name.trim() !== old}<p class="note">{say("notations.renameNote")}</p>{/if}
  {#if word}
    <label>
      <span>{say("notations.short")}</span>
      <input bind:value={edit.short} />
    </label>
    <label>
      <span>{say("notations.long")}</span>
      <input bind:value={edit.long} />
    </label>
  {:else}
    <label>
      <span>{say("notations.typst")}</span>
      <input bind:value={edit.typst} spellcheck="false" />
    </label>
    <label>
      <span>{say("notations.latex")}</span>
      <input bind:value={edit.latex} spellcheck="false" />
    </label>
    <p class="preview" aria-label={say("notations.preview")}>{edit.typst || edit.latex || "·"}</p>
    <p class="note">{say("notations.previewNote")}</p>
    <label>
      <span>{say("notations.arguments")}</span>
      <input type="number" min="0" max="9" bind:value={edit.arguments} />
    </label>
    <label>
      <span>{say("notations.units")}</span>
      <input bind:value={edit.units} />
    </label>
    {#if styles.length > 0}
      <label>
        <span>{say("notations.style")}</span>
        <select bind:value={edit.style}>
          <option value="">{say("notations.noStyle")}</option>
          {#each styles as style (style)}<option value={style}>{style}</option>{/each}
        </select>
      </label>
    {/if}
  {/if}
  <label>
    <span>{say("notations.description")}</span>
    <input bind:value={edit.description} />
  </label>
  <label>
    <span>{say("notations.group")}</span>
    <select bind:value={edit.group}>
      <option value="">{say("notations.noGroup")}</option>
      {#each groups as group (group.key)}<option value={group.key}>{group.title || group.key}</option>{/each}
    </select>
  </label>
  <label>
    <span>{say("notations.tags")}</span>
    <input bind:value={tags} />
  </label>
  <div class="row">
    <button type="submit" disabled={!ready}>{say("notations.save")}</button>
    <button type="button" onclick={oncancel}>{say("notations.cancel")}</button>
  </div>
</form>

<style>
  .entry-form {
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
  .row {
    display: flex;
    gap: 6px;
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
  .note.warn {
    color: var(--error);
  }
  .preview {
    margin: 0;
    padding: 6px 8px;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    font-family: ui-monospace, monospace;
    color: var(--paper-ink);
  }
</style>

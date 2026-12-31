<!--
  The form of one entry: a notation (its symbol in Typst and LaTeX, its arguments, what it
  stands for, its units), or an acronym or abbreviation (its short and long forms).

  Texts that depend on the language have one box per language of the file (`PerLanguage`);
  the symbol is one pair of boxes unless "Different per language" is on (`SymbolFields`).
  A group or a keyword the person's library file has and the document lacks is offered too: the
  group comes into the document's file along with the entry.

  Changing the name renames the entry: its uses in formulas and text follow. The symbol is
  shown as it prints under its boxes.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { EntryEdit } from "../../wire/EntryEdit";
  import type { EntryKind } from "../../wire/EntryKind";
  import type { GroupRow } from "../../wire/GroupRow";
  import type { Spelled } from "../../wire/Spelled";
  import { say } from "../../words/words";
  import PerLanguage from "./PerLanguage.svelte";
  import Symbol from "./Symbol.svelte";
  import SymbolFields from "./SymbolFields.svelte";
  import { allGroups, complete, emptyEntry, firstText, isPerLanguage, isWord, nameProblem, sampleOf, keywordsOf } from "./notations";

  interface Props {
    /** The entry being edited; the form works on a copy and gives it back on save. */
    entry: EntryEdit;
    /** The name the entry has in the file; `null` for a new one. */
    old: string | null;
    /** The names of the other entries. */
    taken: string[];
    groups: GroupRow[];
    /** The groups only the library file has: offered too. */
    libraryGroups?: GroupRow[];
    /** The keywords of the document and the library file: suggested while typing. */
    keywordChoices?: string[];
    /** The languages of the file, the default first. */
    languages: string[];
    /** The one the document prints. */
    language: string;
    styles: string[];
    /** Draws symbols as they print. */
    draw: (symbols: Spelled[]) => Promise<(string | null)[]>;
    onsave: (entry: EntryEdit) => void;
    oncancel: () => void;
  }
  let { entry, old, taken, groups, libraryGroups = [], keywordChoices = [], languages, language, styles, draw, onsave, oncancel }: Props = $props();

  const KINDS: EntryKind[] = ["Notation", "Acronym", "Abbreviation"];

  // The form starts from the entry it is given and is then its own: that is the point.
  // svelte-ignore state_referenced_locally
  let edit = $state({ ...emptyEntry(entry.kind, languages[0]), ...structuredClone($state.snapshot(entry)) });
  // svelte-ignore state_referenced_locally
  let keywords = $state(entry.keywords.join(", "));

  const problem = $derived(nameProblem(edit.name, taken));
  const ready = $derived(problem === null && complete(edit, languages[0] ?? "en"));
  const choices = $derived(allGroups(groups, libraryGroups));
  const word = $derived(isWord(edit.kind));

  /** What is in the form now, as one text: to tell whether anything was typed in it. */
  const written = (): string => JSON.stringify([$state.snapshot(edit), keywords]);
  const atFirst = written();

  /** Whether the form holds something that closing it would lose. */
  export function changed(): boolean {
    return written() !== atFirst;
  }

  // The keyboard goes where the first thing is to be typed.
  let nameField: HTMLInputElement | undefined = $state();
  onMount(() => nameField?.focus());

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    if (ready) onsave({ ...edit, name: edit.name.trim(), keywords: keywordsOf(keywords) });
  }
</script>

<form class="card entry-form" onsubmit={submit} aria-label={say(old === null ? "notations.new" : "notations.edit")}>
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
    <input bind:this={nameField} bind:value={edit.name} aria-invalid={problem !== null && edit.name !== ""} spellcheck="false" />
  </label>
  {#if problem === "form"}<p class="note warn">{say("notations.nameForm")}</p>{/if}
  {#if problem === "taken"}<p class="note warn">{say("notations.nameTaken")}</p>{/if}
  {#if old !== null && edit.name.trim() !== old}<p class="note">{say("notations.renameNote")}</p>{/if}
  {#if word}
    <PerLanguage label={say("notations.short")} words={edit.short} {languages} onchange={(words) => (edit.short = words)} />
    <PerLanguage label={say("notations.long")} words={edit.long} {languages} onchange={(words) => (edit.long = words)} />
  {:else}
    <SymbolFields symbol={edit.symbol} {languages} onchange={(symbol) => (edit.symbol = symbol)} />
    {#if sampleOf(edit)}
      <div class="preview" role="group" aria-label={say("notations.preview")}>
        {#each edit.symbol as { language } (language)}
          {#if sampleOf(edit, language)}<span class="one">{#if isPerLanguage(edit.symbol)}<small>{language}</small>{/if}<Symbol entry={edit} {language} {draw} /></span>{/if}
        {/each}
      </div>
    {/if}
    <label>
      <span>{say("notations.arguments")}</span>
      <input type="number" min="0" max="9" bind:value={edit.arguments} />
    </label>
    <PerLanguage label={say("notations.units")} words={edit.units} {languages} onchange={(words) => (edit.units = words)} />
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
  <PerLanguage label={say("notations.description")} words={edit.description} {languages} onchange={(words) => (edit.description = words)} />
  <label>
    <span>{say("notations.group")}</span>
    <select bind:value={edit.group}>
      <option value="">{say("notations.noGroup")}</option>
      {#each choices as { group, fromLibrary } (group.key)}
        <option value={group.key}>{firstText(group.title, language) || group.key}{fromLibrary ? ` (${say("notations.fromLibrary")})` : ""}</option>
      {/each}
    </select>
  </label>
  <label>
    <span>{say("notations.keywords")}</span>
    <input bind:value={keywords} list="notation-keyword-choices" />
    <datalist id="notation-keyword-choices">
      {#each keywordChoices as keyword (keyword)}<option value={keyword}></option>{/each}
    </datalist>
  </label>
  <div class="row form-end">
    <button type="submit" class="main" disabled={!ready}>{say("notations.save")}</button>
    <button type="button" onclick={oncancel}>{say("notations.cancel")}</button>
  </div>
</form>

<style>
  .entry-form {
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
  .row {
    display: flex;
    gap: 6px;
  }
  .note {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .note.warn {
    color: var(--error);
  }
  .preview {
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--panel);
    font-family: var(--mono);
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
  }
  /* A symbol, after the code of its language when there are several. */
  .one {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink-soft);
  }
  label > select,
  label > input {
    font-size: var(--text);
  }
</style>

<!--
  The notation manager: the notations and acronyms of the document's `notations.toml`, as a
  list beside the pages, with a form to add and edit them and a review to import the macros
  of a LaTeX preamble.

  The list is asked again from the session whenever the document changes (its `revision`
  grows). Every change goes through `document.changeNotations`: the session writes the file
  without touching what it did not change, a new name changes the formulas and the text
  that use the old one, and each change is one step of undo. "Insert" puts the entry at the
  caret.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { EntryEdit } from "../../wire/EntryEdit";
  import type { ImportItem } from "../../wire/ImportItem";
  import type { NotationRow } from "../../wire/NotationRow";
  import type { NotationUse } from "../../wire/NotationUse";
  import type { Notations } from "../../wire/Notations";
  import { say } from "../../words/words";
  import EntryForm from "./EntryForm.svelte";
  import ImportPreamble from "./ImportPreamble.svelte";
  import NotationItem from "./NotationItem.svelte";
  import { emptyEntry, filterRows, insertionOf, moveTarget, namesOf, nameProblem, sectionsOf } from "./notations";

  interface Props {
    document: OpenDocument;
    /** Grows when the person asks for a new notation (a command): the form opens. */
    newRequest?: number;
    /** Called after a click that goes to the pages, so that the app gives them the keyboard. */
    onwent?: () => void;
  }
  let { document, newRequest = 0, onwent }: Props = $props();

  let found = $state<Notations | null>(null);
  let query = $state("");
  /** The entry in the form, and the name it has in the file (`null` for a new one). */
  let editing: { entry: EntryEdit; old: string | null } | null = $state(null);
  let importing = $state(false);
  /** The entry being renamed, and the name being typed. */
  let renaming: { old: string; name: string } | null = $state(null);
  let grouping: { key: string; title: string } | null = $state(null);
  /** What the last change said, or why it failed. */
  let said = $state("");
  let failed = $state(false);

  $effect(() => {
    void document.revision;
    void document.notations().then((now) => (found = now));
  });

  // A request for a new notation (the command) opens the form.
  let seen = 0;
  $effect(() => {
    if (newRequest !== seen) {
      seen = newRequest;
      newEntry();
    }
  });

  const rows = $derived(found?.rows ?? []);
  const names = $derived(namesOf(rows));
  const sections = $derived(sectionsOf(filterRows(rows, query), found?.groups ?? []));
  const renameProblem = $derived.by(() => {
    const now = renaming;
    return now === null ? null : nameProblem(now.name, names.filter((one) => one !== now.old));
  });

  function newEntry(): void {
    importing = false;
    renaming = null;
    editing = { entry: emptyEntry(), old: null };
  }

  /** Runs a change; says that it was done, or why it could not be. */
  async function change(run: () => Promise<unknown>): Promise<boolean> {
    try {
      await run();
      said = "";
      failed = false;
      return true;
    } catch (error) {
      said = String(error instanceof Error ? error.message : error);
      failed = true;
      return false;
    }
  }

  async function save(entry: EntryEdit): Promise<void> {
    const old = editing?.old ?? null;
    if (await change(() => document.changeNotations({ type: "Put", value: { old, entry } }))) editing = null;
  }

  async function rename(): Promise<void> {
    if (!renaming || renameProblem !== null) return;
    const row = rows.find((one) => one.entry.name === renaming?.old);
    if (!row) return;
    const entry = { ...row.entry, name: renaming.name.trim() };
    if (await change(() => document.changeNotations({ type: "Put", value: { old: row.entry.name, entry } }))) renaming = null;
  }

  async function saveGroup(): Promise<void> {
    if (!grouping) return;
    const { key, title } = grouping;
    if (await change(() => document.changeNotations({ type: "PutGroup", value: { old: null, key: key.trim(), title } }))) grouping = null;
  }

  async function accept(items: ImportItem[]): Promise<void> {
    if (await change(() => document.changeNotations({ type: "Import", value: { items } }))) importing = false;
  }

  function move(row: NotationRow, direction: "up" | "down"): void {
    const target = moveTarget(rows, row.entry.name, direction);
    if (target) void change(() => document.changeNotations({ type: "Move", value: { name: row.entry.name, before: target.before } }));
  }

  function insert(row: NotationRow): void {
    document.input({ type: "Put", value: [insertionOf(row.entry)] });
    onwent?.();
  }

  function go(use: NotationUse): void {
    document.input({ type: "Select", value: { type: "Text", value: { anchor: use.at, focus: use.at } } });
    onwent?.();
  }
</script>

<section class="notations" aria-label={say("notations.title")}>
  <h2>{say("notations.title")} <span class="count">{say("notations.count", { count: rows.length })}</span></h2>
  <div class="tools">
    <button type="button" onclick={newEntry}>{say("notations.new")}</button>
    <button type="button" onclick={() => ((importing = !importing), (editing = null))}>{say("notations.import")}</button>
    <button type="button" onclick={() => (grouping = { key: "", title: "" })}>{say("notations.newGroup")}</button>
  </div>
  {#if said}<p class="said" class:failed role={failed ? "alert" : "status"}>{said}</p>{/if}
  {#if found && found.undefined.length > 0}
    <p class="said failed">{say("notations.undefined", { names: found.undefined.join(", ") })}</p>
  {/if}
  {#if found && !found.readable && rows.length === 0}<p class="said">{say("notations.noFile")}</p>{/if}
  {#if importing}
    <ImportPreamble
      onread={(text) => document.readPreamble(text)}
      onaccept={(items) => void accept(items)}
      oncancel={() => (importing = false)}
    />
  {/if}
  {#if grouping}
    <form class="inline" aria-label={say("notations.newGroup")} onsubmit={(event) => (event.preventDefault(), void saveGroup())}>
      <input bind:value={grouping.key} aria-label={say("notations.groupKey")} placeholder={say("notations.groupKey")} spellcheck="false" />
      <input bind:value={grouping.title} aria-label={say("notations.groupTitle")} placeholder={say("notations.groupTitle")} />
      <button type="submit" disabled={grouping.key.trim() === ""}>{say("notations.save")}</button>
      <button type="button" onclick={() => (grouping = null)}>{say("notations.cancel")}</button>
    </form>
  {/if}
  {#if renaming}
    <form class="inline" aria-label={say("notations.rename")} onsubmit={(event) => (event.preventDefault(), void rename())}>
      <input bind:value={renaming.name} aria-label={say("notations.newName")} spellcheck="false" aria-invalid={renameProblem !== null} />
      <button type="submit" disabled={renameProblem !== null}>{say("notations.rename")}</button>
      <button type="button" onclick={() => (renaming = null)}>{say("notations.cancel")}</button>
    </form>
    <p class="said">{say("notations.renameNote")}</p>
  {/if}
  {#if editing}
    <EntryForm
      entry={editing.entry}
      old={editing.old}
      taken={names.filter((one) => one !== editing?.old)}
      groups={found?.groups ?? []}
      styles={found?.styles ?? []}
      onsave={(entry) => void save(entry)}
      oncancel={() => (editing = null)}
    />
  {/if}
  <input type="search" bind:value={query} aria-label={say("notations.search")} placeholder={say("notations.search")} />
  {#each sections as section (section.key)}
    <h3 style:padding-left="{section.depth * 10}px">{section.key === "" ? say("notations.ungrouped") : section.title}</h3>
    {#each section.rows as row (row.entry.name)}
      <NotationItem
        {row}
        oninsert={() => insert(row)}
        onedit={() => ((importing = false), (editing = { entry: row.entry, old: row.entry.name }))}
        onrename={() => (renaming = { old: row.entry.name, name: row.entry.name })}
        onduplicate={() => void change(() => document.changeNotations({ type: "Duplicate", value: { name: row.entry.name } }))}
        ondelete={() => void change(() => document.changeNotations({ type: "Remove", value: { name: row.entry.name } }))}
        onmove={(direction) => move(row, direction)}
        ongo={go}
      />
    {/each}
  {:else}
    <p class="empty">{say(rows.length === 0 ? "notations.none" : "notations.noMatch")}</p>
  {/each}
</section>

<style>
  .notations {
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    box-sizing: border-box;
    padding: 10px;
    overflow: auto;
    background: var(--panel);
  }
  h2,
  h3 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .count {
    font-weight: 400;
    text-transform: none;
  }
  .tools,
  .inline {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  input {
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
  p {
    margin: 0;
  }
  .said {
    font-size: 11px;
    color: var(--ink-soft);
  }
  .said.failed {
    color: var(--error);
  }
  .empty {
    color: var(--ink-soft);
  }
</style>

<!--
  The files attached to an entry: each with what the person calls it, and what can be done with it. A
  file that is missing stays in the list, with a way to say where it is. Nothing here deletes a file.
-->
<script lang="ts">
  import Icon from "$ui/icons/Icon.svelte";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import type { FileRow } from "$ui/wire/FileRow";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import { nameOf } from "./batch.svelte";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
    entry: BibEntryRow;
    files: FileRow[];
    /** Whether files are held over the list. */
    over: boolean;
    onattach: () => void;
  }
  let { backend, library, tools, entry, files, over, onattach }: Props = $props();

  /** The path of the file whose description is being typed. */
  let describing: string | null = $state(null);
  let words = $state("");
  // What is typed is for one entry.
  $effect(() => {
    void entry.key;
    describing = null;
  });

  function describe(row: FileRow): void {
    describing = row.file.path;
    words = row.file.name;
  }

  async function describeAs(row: FileRow): Promise<void> {
    const file = { ...row.file, name: words.trim() };
    const done = await tools.run(async () => {
      await library.changeBibEntries({ type: "ChangeFile", value: { key: entry.key, path: row.file.path, file } });
    });
    if (done) describing = null;
  }

  function open(row: FileRow, folder: boolean): void {
    const web = row.state === "Web";
    void tools.run(() => (web ? library.openPage(row.place) : library.openAttached(entry.key, row.file.path, folder)));
  }

  function remove(row: FileRow): void {
    void tools.run(async () => {
      await library.changeBibEntries({ type: "Detach", value: { key: entry.key, path: row.file.path } });
      return say(row.state === "Web" || row.state === "Missing" ? "manager.file.removed" : "manager.file.removedKept", { name: nameOf(row.file.path) });
    });
  }

  async function locate(row: FileRow): Promise<void> {
    const found = await backend.chooseFile();
    if (found) await tools.run(() => library.locate(entry.key, row.file.path, found));
  }

  /** Gives the keyboard to the field as it shows. */
  const focused = (field: HTMLInputElement): void => field.focus();
</script>

<section class:over data-files aria-label={say("manager.files")}>
  <h3>
    {say("manager.files")}
    <button type="button" class="link" onclick={onattach}>{say("manager.attachFile")}</button>
  </h3>
  {#if files.length > 0}
    <ul>
      {#each files as row, rank (`${rank} ${row.file.path}`)}
        {@const name = nameOf(row.file.path)}
        <li aria-label={row.file.name || name}>
          {#if describing === row.file.path}
            <form onsubmit={(event) => (event.preventDefault(), void describeAs(row))}>
              <input
                use:focused
                bind:value={words}
                aria-label={say("manager.file.description")}
                placeholder={say("manager.file.description")}
                onkeydown={(event) => event.key === "Escape" && (event.stopPropagation(), (describing = null))}
              />
              <button type="submit">{say("manager.save")}</button>
            </form>
          {:else}
            <p class="name" data-tip={row.place}>
              <strong>{row.file.name || name}</strong>
              {#if row.file.name}<span class="hint">{name}</span>{/if}
              {#if row.state === "Missing"}<span class="badge warn">{say("manager.file.missing")}</span>{/if}
            </p>
          {/if}
          <div class="tools">
            {#if row.state === "Opens" || row.state === "Web"}<button type="button" class="link" onclick={() => open(row, false)}>{say("manager.file.open")}</button>{/if}
            {#if row.state === "Opens" || row.state === "Shown"}<button type="button" class="link" onclick={() => open(row, true)}>{say("manager.file.show")}</button>{/if}
            {#if row.state === "Missing"}<button type="button" class="link" onclick={() => void locate(row)}>{say("manager.file.locate")}</button>{/if}
            <button type="button" class="quiet icon" aria-label={say("manager.file.describe")} data-tip={say("manager.file.describe")} onclick={() => describe(row)}><Icon name="edit" size={14} /></button>
            <button type="button" class="quiet icon" aria-label={say("manager.file.remove")} data-tip={say("manager.file.removeHelp")} onclick={() => remove(row)}><Icon name="close" size={14} /></button>
          </div>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="hint">{say("manager.file.none")}</p>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    border-radius: var(--radius);
  }
  .over {
    outline: 2px dashed var(--accent);
    outline-offset: 4px;
  }
  h3 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 24px;
    padding-bottom: 2px;
    border-bottom: 1px solid var(--line);
  }
  .link {
    font-weight: 400;
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
  }
  .name {
    flex: 1 1 200px;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  form {
    flex: 1 1 200px;
    display: flex;
    gap: var(--space-2);
  }
  input {
    flex: 1;
    min-width: 0;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }
  .tools .icon {
    margin-left: calc(var(--space-3) - var(--space-5));
  }
</style>

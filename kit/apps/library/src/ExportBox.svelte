<!--
  Writing part of a library to a file, or to the clipboard: which entries, and as what. The
  person's own notes stay out of a `.bib` unless they are asked for.
-->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { dialog } from "$ui/parts/dialog";
  import type { ExportForm } from "$ui/wire/ExportForm";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
    /** The entries chosen in the list, those listed, and all. */
    chosen: string[];
    shown: string[];
    all: string[];
    /** The groups of the notations, each with its names. */
    groups?: [string, string[]][];
    onclose: () => void;
  }
  let { backend, library, tools, chosen, shown, all, groups = [], onclose }: Props = $props();

  /** The formats of a notation file, with the ending of each. */
  const FORMS: [Exclude<ExportForm, "Bibtex" | "BibtexWhole">, string][] = [
    ["LatexPreamble", "tex"],
    ["TypstModule", "typ"],
    ["LatexTable", "tex"],
    ["TypstTable", "typ"],
    ["Notations", "toml"],
  ];
  // The box is made for the entries as they are now.
  // svelte-ignore state_referenced_locally
  const entries = library.state.kind === "Bibliography";
  // svelte-ignore state_referenced_locally
  let which: "chosen" | "shown" | "all" = $state(chosen.length > 1 ? "chosen" : shown.length < all.length ? "shown" : "all");
  let personal = $state(false);
  let form: ExportForm = $state("LatexPreamble");
  let group = $state("");

  const parts = $derived([
    { id: "chosen" as const, names: chosen },
    { id: "shown" as const, names: shown },
    { id: "all" as const, names: all },
  ].filter((part) => part.id === "all" || part.names.length > 0));
  const names = $derived(entries || group === "" ? (parts.find((part) => part.id === which)?.names ?? all) : (groups.find(([title]) => title === group)?.[1] ?? []));
  const written: ExportForm = $derived(entries ? (personal ? "BibtexWhole" : "Bibtex") : form);

  async function save(): Promise<void> {
    const ending = entries ? "bib" : (FORMS.find(([name]) => name === form)?.[1] ?? "txt");
    const path = await backend.chooseTarget(`${entries ? "references" : "notations"}.${ending}`);
    if (!path) return;
    const done = await tools.run(async () => {
      await library.export($state.snapshot(names), written, path);
      return { text: say("manager.exported", { path }), path };
    });
    if (done) onclose();
  }

  async function copy(): Promise<void> {
    const done = await tools.run(async () => {
      await backend.copy(await library.exportText($state.snapshot(names), written));
      return say("manager.copied");
    });
    if (done) onclose();
  }
</script>

<div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && onclose()}>
  <div role="dialog" tabindex="-1" aria-label={say("manager.export.save")} use:dialog={onclose}>
  <form class="dialog box" onsubmit={(event) => (event.preventDefault(), void save())}>
    <h2>{say("manager.export.save")}</h2>
    {#if !entries}
      <label class="field">
        <span>{say("manager.export.form")}</span>
        <select bind:value={form}>
          {#each FORMS as [name] (name)}<option value={name}>{say(`manager.export.${name}`)}</option>{/each}
        </select>
      </label>
      {#if groups.length > 0}
        <label class="field">
          <span>{say("manager.export.group")}</span>
          <select bind:value={group}>
            <option value="">{say("manager.export.everyGroup")}</option>
            {#each groups as [title] (title)}<option value={title}>{title}</option>{/each}
          </select>
        </label>
      {/if}
    {/if}
    {#if entries || group === ""}
      <fieldset>
        <legend>{say("manager.exportWhat")}</legend>
        {#each parts as part (part.id)}
          <label class="check"><input type="radio" bind:group={which} value={part.id} />{say(`manager.export.${part.id}`, { count: part.names.length })}</label>
        {/each}
      </fieldset>
    {/if}
    {#if entries}
      <div>
        <label class="check"><input type="checkbox" bind:checked={personal} />{say("manager.export.personal")}</label>
        <p class="hint">{say("manager.export.personalHint")}</p>
      </div>
    {/if}
    <div class="actions">
      <button type="button" onclick={onclose}>{say("manager.cancel")}</button>
      <button type="button" disabled={names.length === 0} onclick={() => void copy()}>{say("manager.export.copy")}</button>
      <button type="submit" class="main" disabled={names.length === 0}>{say("manager.export")}</button>
    </div>
  </form>
  </div>
</div>

<style>
  [role="dialog"] {
    max-width: 100%;
    outline: none;
  }
  .box {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-6);
    width: 400px;
    max-width: 100%;
    padding: 20px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 24px;
  }
  .hint {
    padding-left: 20px;
  }
</style>

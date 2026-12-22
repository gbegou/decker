<!--
  decker Write: the start screen, or the window of the open document.

  The app can be started for a document: `decker-write /path/to/folder`, or, in a
  browser (development, tests), `?open=/path/to/folder` in the address of the page.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { report } from "$ui/diagnosis/lines";
  import { OpenDocument } from "$ui/document/open.svelte";
  import type { PanelWindows } from "$ui/panels/windows";
  import DiagnosisRow from "$ui/parts/diagnosis/DiagnosisRow.svelte";
  import KeyFields from "$ui/parts/KeyFields.svelte";
  import Settings from "$ui/parts/Settings.svelte";
  import { author, forget, nameOf, recent, remember, setAuthor } from "$ui/settings/settings";
  import type { Diagnostic } from "$ui/wire/Diagnostic";
  import { say } from "$ui/words/words";
  import Editor from "./Editor.svelte";

  interface Props {
    backend: Backend;
    /** How the managers get windows of their own. */
    windows: PanelWindows;
  }
  let { backend, windows }: Props = $props();

  /** The open document, if any. */
  let document: OpenDocument | null = $state(null);
  /** Why the last document could not be opened or made. */
  let failure: string | null = $state(null);
  /** The name that signs tracked changes and comments. */
  let name = $state(author(localStorage));
  /** The documents opened lately, the last one first. */
  let lately = $state(recent(localStorage));
  /** Whether the box of the settings shows. */
  let settings = $state(false);

  async function open(path: string): Promise<void> {
    failure = null;
    try {
      const opened = await OpenDocument.open(backend, path, name);
      await document?.close();
      document = opened;
      remember(localStorage, path);
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      report("open", `${path}: ${failure}`);
      // A document that is gone is not offered again.
      forget(localStorage, path);
    }
    lately = recent(localStorage);
  }

  async function choose(): Promise<void> {
    const path = await backend.chooseDocument();
    if (path) await open(path);
  }

  /** Asks for a folder and opens it as a document. */
  async function chooseFolder(): Promise<void> {
    const path = await backend.chooseFolder();
    if (path) await open(path);
  }

  /** Asks where, makes a new document there, and opens it. */
  async function create(): Promise<void> {
    const path = await backend.chooseNewDocument();
    if (!path) return;
    failure = null;
    try {
      // The document starts with the name of its file as its title.
      await OpenDocument.create(backend, path, nameOf(path));
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      report("open", `a new document: ${failure}`);
      return;
    }
    await open(path);
  }

  /** What the last import did not understand; `null` when nothing was imported. */
  let imported: Diagnostic[] | null = $state(null);

  /**
   * Asks for a file of another format and for a folder, reads the file as a new
   * document there, and opens it.
   */
  async function importFile(): Promise<void> {
    const source = await backend.chooseImport();
    if (!source) return;
    const path = await backend.chooseNewDocument();
    if (!path) return;
    failure = null;
    try {
      const remarks = await OpenDocument.importFrom(backend, source, path);
      await open(path);
      imported = remarks;
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }

  /** Whether the person is saying which shared document to join. */
  let joining = $state(false);
  /** Where the document to join is shared. */
  let place = $state("");
  /** What opens the shared place, when it asks. */
  let key = $state({ name: "", secret: "" });
  /** Whether the shared place asked who is there. */
  let needsKey = $state(false);

  /** Asks where to put it, copies a shared document there, and opens it. */
  async function join(): Promise<void> {
    const path = await backend.chooseNewDocument();
    if (!path) return;
    failure = null;
    try {
      needsKey = (await OpenDocument.join(backend, place, path, key)) === "NeedsKey";
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      return;
    }
    if (needsKey) return;
    joining = false;
    await open(path);
  }

  /** Keeps the name of the person, and signs with it from now on. */
  function sign(as: string): void {
    settings = false;
    setAuthor(localStorage, as);
    name = author(localStorage);
    document?.setAuthor(name);
  }

  // The app may have been started for a document. `onMount` runs once, when this
  // component is first shown.
  onMount(async () => {
    const path = await backend.startDocument();
    if (path) await open(path);
  });
</script>

<!-- A warning from the browser before the window closes on unsaved work. -->
<svelte:window
  onbeforeunload={(event) => {
    if (document?.modified) event.preventDefault();
  }}
/>

{#if document}
  <!-- The key makes a fresh editor for another document. -->
  {#key document.session}
    <Editor {backend} {document} {windows} onopen={choose} oncreate={create} onopenat={open} onimport={importFile} onsettings={() => (settings = true)} />
  {/key}
  {#if imported}
    <!-- What the import did not understand, until the person has read it. -->
    <div class="toast notice" role="status">
      {say("import.done")}
      {#if imported.length > 0}
        <ul class="remarks" aria-label={say("import.remarks")}>
          {#each imported as remark}
            <li>{remark.message}</li>
          {/each}
        </ul>
      {/if}
      <button type="button" onclick={() => (imported = null)}>OK</button>
    </div>
  {/if}
  {#if failure}
    <!-- Another document was asked for and could not be had: this one stays. -->
    <div class="toast" role="alert">
      {say("start.failed")} {failure}
      <button type="button" onclick={() => (failure = null)}>OK</button>
    </div>
  {/if}
{:else}
  <div class="start">
    <h1>{say("start.title")}</h1>
    <p>{say("start.lead")}</p>
    <div class="row">
      <button type="button" class="main" onclick={create}>{say("start.new")}</button>
      <button type="button" class="main" onclick={choose}>{say("start.open")}</button>
      <button type="button" class="main" onclick={chooseFolder}>{say("start.openFolder")}</button>
      <button type="button" class="main" onclick={importFile}>{say("start.import")}</button>
      <button type="button" class="main" onclick={() => (joining = !joining)}>{say("start.join")}</button>
    </div>
    {#if joining}
      <form
        class="join"
        onsubmit={(event) => {
          event.preventDefault();
          void join();
        }}
      >
        <p>{say("start.joinLead")}</p>
        <input bind:value={place} aria-label={say("sharing.place")} placeholder={say("sharing.place")} />
        {#if needsKey}
          <KeyFields bind:key />
        {/if}
        <button type="submit" class="main" disabled={place.trim() === ""}>{say("start.joinGo")}</button>
      </form>
    {/if}
    {#if failure}
      <p class="failure" role="alert">{say("start.failed")} {failure}</p>
    {/if}
    {#if lately.length > 0}
      <nav aria-label={say("start.recent")}>
        <h2>{say("start.recent")}</h2>
        {#each lately as path}
          <button type="button" class="recent" onclick={() => open(path)}>
            <strong>{nameOf(path)}</strong>
            <span>{path}</span>
          </button>
        {/each}
      </nav>
    {/if}
    <label>
      <span>{say("start.name")}</span>
      <input value={name} autocomplete="name" onchange={(event) => sign(event.currentTarget.value)} />
    </label>
    <DiagnosisRow />
  </div>
{/if}

{#if settings}
  <Settings {name} ondone={sign} />
{/if}

<style>
  .start {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    font-weight: 600;
  }
  h2 {
    margin: 0 0 4px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  p {
    margin: 0 0 12px;
    color: var(--ink-soft);
  }
  .row {
    display: flex;
    gap: 8px;
  }
  button.main {
    border: 0;
    border-radius: var(--radius);
    background: var(--accent);
    color: white;
    padding: 8px 18px;
    cursor: pointer;
  }
  form.join {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: min(480px, 90vw);
    margin-top: 8px;
  }
  form.join p {
    margin: 0;
  }
  form.join input {
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    font: inherit;
  }
  button.main:disabled {
    opacity: 0.5;
    cursor: default;
  }
  nav {
    display: flex;
    flex-direction: column;
    width: min(480px, 90vw);
    margin-top: 20px;
  }
  button.recent {
    display: flex;
    flex-direction: column;
    border: 0;
    border-radius: var(--radius);
    background: none;
    padding: 6px 8px;
    text-align: left;
    cursor: pointer;
    color: var(--ink);
    font: inherit;
  }
  button.recent:hover {
    background: var(--hover);
  }
  button.recent span {
    color: var(--ink-soft);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: min(480px, 90vw);
    margin-top: 20px;
    color: var(--ink-soft);
  }
  input {
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
  }
  .failure {
    color: var(--error);
    max-width: 60ch;
    text-align: center;
  }
  .toast {
    position: fixed;
    bottom: 40px;
    left: 50%;
    transform: translateX(-50%);
    max-width: 70ch;
    padding: 8px 14px;
    border: 1px solid var(--error);
    border-radius: var(--radius);
    background: var(--panel);
    color: var(--error);
    z-index: 15;
  }

  /* Good news is not written in the colour of errors; a long list scrolls. */
  .toast.notice {
    border-color: var(--line);
    color: inherit;
    max-height: 40vh;
    overflow-y: auto;
  }

  .toast .remarks {
    margin: 6px 0;
    padding-left: 1.2rem;
  }
</style>

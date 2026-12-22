<!--
  decker Stage: the start screen, or the window of the open presentation.

  The app can be started for a presentation: `decker-stage /path/to/folder`, or, in a
  browser (development, tests), `?open=/path/to/folder` in the address of the page.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import DiagnosisRow from "$ui/parts/diagnosis/DiagnosisRow.svelte";
  import Settings from "$ui/parts/Settings.svelte";
  import { author, forget, nameOf, recent, remember, setAuthor } from "$ui/settings/settings";
  import { OpenPresentation } from "$ui/slides/open.svelte";
  import { createWithLayouts } from "$ui/slides/reuse.svelte";
  import type { Diagnostic } from "$ui/wire/Diagnostic";
  import { say } from "$ui/words/words";
  import Editor from "./Editor.svelte";

  interface Props {
    backend: Backend;
  }
  let { backend }: Props = $props();

  /** The open presentation, if any. */
  let presentation: OpenPresentation | null = $state(null);
  /** Why the last presentation could not be opened or made. */
  let failure: string | null = $state(null);
  /** The name that signs what is signed. */
  let name = $state(author(localStorage));
  /** The presentations opened lately, the last one first. */
  let lately = $state(recent(localStorage));
  /** Whether the box of the settings shows. */
  let settings = $state(false);
  /** What the last import did not understand; `null` when nothing was imported. */
  let imported: Diagnostic[] | null = $state(null);

  /** The words of an error, whatever was thrown. */
  const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));

  async function open(path: string): Promise<void> {
    failure = null;
    try {
      const opened = await OpenPresentation.open(backend, path, name, say("stage.notPresentation"));
      await presentation?.close();
      presentation = opened;
      remember(localStorage, path);
    } catch (error) {
      failure = reason(error);
      // A presentation that is gone is not offered again.
      forget(localStorage, path);
    }
    lately = recent(localStorage);
  }

  async function choose(): Promise<void> {
    const path = await backend.chooseDocument();
    if (path) await open(path);
  }

  /** Asks for a folder and opens it as a presentation. */
  async function chooseFolder(): Promise<void> {
    const path = await backend.chooseFolder();
    if (path) await open(path);
  }

  /** Asks where, makes a new presentation there, and opens it. */
  async function create(): Promise<void> {
    const path = await backend.chooseNewDocument();
    if (!path) return;
    failure = null;
    try {
      // The presentation starts with the name of its file as its title.
      await OpenPresentation.create(backend, path, nameOf(path), say("stage.defaultTheme"));
    } catch (error) {
      failure = reason(error);
      return;
    }
    await open(path);
  }

  /** Asks for a file of layouts (or a presentation) and where, makes a new presentation with them, and opens it. */
  async function createFrom(): Promise<void> {
    const layouts = await backend.choosePresentation?.();
    if (!layouts) return;
    const path = await backend.chooseNewDocument();
    if (!path) return;
    failure = null;
    try {
      await createWithLayouts(backend, path, nameOf(path), layouts);
    } catch (error) {
      failure = reason(error);
      return;
    }
    await open(path);
  }

  /** Asks for a PowerPoint file and a folder, reads the file as a new presentation there, and opens it. */
  async function importFile(): Promise<void> {
    const source = await backend.chooseImport();
    if (!source) return;
    const path = await backend.chooseNewDocument();
    if (!path) return;
    failure = null;
    try {
      const remarks = await OpenPresentation.importFrom(backend, source, path);
      await open(path);
      imported = remarks;
    } catch (error) {
      failure = reason(error);
    }
  }

  /** Keeps the name of the person, and signs with it from now on. */
  function sign(as: string): void {
    settings = false;
    setAuthor(localStorage, as);
    name = author(localStorage);
    presentation?.setAuthor(name);
  }

  // The app may have been started for a presentation. `onMount` runs once, when this
  // component is first shown.
  onMount(async () => {
    const path = await backend.startDocument();
    if (path) await open(path);
  });
</script>

<!-- A warning from the browser before the window closes on unsaved work. -->
<svelte:window
  onbeforeunload={(event) => {
    if (presentation?.modified) event.preventDefault();
  }}
/>

{#if presentation}
  <!-- The key makes a fresh editor for another presentation. -->
  {#key presentation.session}
    <Editor {backend} {presentation} onopen={choose} oncreate={create} onopenat={open} onimport={importFile} onsettings={() => (settings = true)} onlayouts={createFrom} />
  {/key}
  {#if imported}
    <div class="toast notice" role="status">
      {say("import.done")}
      {#if imported.length > 0}
        <ul class="remarks" aria-label={say("import.remarks")}>
          {#each imported as remark}<li>{remark.message}</li>{/each}
        </ul>
      {/if}
      <button type="button" onclick={() => (imported = null)}>OK</button>
    </div>
  {/if}
  {#if failure}
    <!-- Another presentation was asked for and could not be had: this one stays. -->
    <div class="toast" role="alert">
      {say("stage.failed")} {failure}
      <button type="button" onclick={() => (failure = null)}>OK</button>
    </div>
  {/if}
{:else}
  <div class="start">
    <h1>{say("stage.title")}</h1>
    <p>{say("stage.lead")}</p>
    <div class="row">
      <button type="button" class="main" onclick={create}>{say("stage.new")}</button>
      <button type="button" class="main" onclick={createFrom}>{say("stage.newFromLayouts")}</button>
      <button type="button" class="main" onclick={choose}>{say("stage.open")}</button>
      <button type="button" class="main" onclick={chooseFolder}>{say("stage.openFolder")}</button>
      <button type="button" class="main" onclick={importFile}>{say("stage.import")}</button>
    </div>
    {#if failure}
      <p class="failure" role="alert">{say("stage.failed")} {failure}</p>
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
    color: var(--paper);
    padding: 8px 18px;
    cursor: pointer;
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
    color: var(--paper-ink);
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

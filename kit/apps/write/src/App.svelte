<!--
  decker Write: the start screen, or the window of the open document.

  The app can be started for a document: `decker write /path/to/folder`, or, in a
  browser (development, tests), `?open=/path/to/folder` in the address of the page.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { receive } from "$ui/backend/handed";
  import { report } from "$ui/diagnosis/lines";
  import { OpenDocument } from "$ui/document/open.svelte";
  import { importInto } from "$ui/session/openFile.svelte";
  import { isAlone, type DocumentWindows } from "$ui/panels/documents";
  import type { PanelWindows } from "$ui/panels/windows";
  import { showLibrary } from "$ui/library/open.svelte";
  import KeyFields from "$ui/parts/KeyFields.svelte";
  import Settings from "$ui/parts/Settings.svelte";
  import StartScreen from "$ui/parts/StartScreen.svelte";
  import { author, forget, nameOf, recent, remember, setAuthor } from "$ui/settings/settings";
  import type { Diagnostic } from "$ui/wire/Diagnostic";
  import { say } from "$ui/words/words";
  import Editor from "./Editor.svelte";

  interface Props {
    backend: Backend;
    /** How the managers get windows of their own. */
    windows: PanelWindows;
    /** How chapters do. */
    documents: DocumentWindows;
  }
  let { backend, windows, documents }: Props = $props();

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

  /** Opens the document at a path. */
  async function open(path: string): Promise<void> {
    failure = null;
    try {
      const opened = await OpenDocument.open(backend, path, name, say("start.notDocument"));
      await document?.close();
      document = opened;
      // A chapter opened from its document is not one more document opened lately.
      if (!isAlone(location.search) || !opened.chapter) remember(localStorage, path);
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      report("open", `${path}: ${failure}`);
      // A document that is gone is not offered again.
      forget(localStorage, path);
    }
    lately = recent(localStorage);
  }

  /** The open file goes on under another name ("Save as"): that is the one opened lately. */
  function onmoved(path: string): void {
    remember(localStorage, path);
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
      const problems = await importInto(backend, source, path);
      await open(path);
      imported = problems;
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

  /** Shows the person's bibliography, in decker Library. */
  async function openLibrary(): Promise<void> {
    failure = null;
    try {
      await showLibrary(backend, "Bibliography");
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }

  /** Stops hearing the files the system hands over. */
  let stopReceiving = () => {};
  onDestroy(() => stopReceiving());

  // The app may have been started for a document. `onMount` runs once, when this
  // component is first shown.
  onMount(async () => {
    const path = await backend.startDocument();
    if (path) await open(path);
    // The files a Mac hands over, now and later.
    stopReceiving = receive(backend.handed, {
      shown: () => document?.path ?? null,
      open,
      failed: (why) => (failure = why),
    });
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
    <Editor {backend} {document} {windows} {documents} onopen={choose} oncreate={create} onopenat={(path) => void open(path)} {onmoved} onimport={importFile} onsettings={() => (settings = true)} />
  {/key}
  {#if imported}
    <!-- What the import did not understand, until the person has read it. -->
    <div class="toast" role="status">
      {say("import.done")}
      {#if imported.length > 0}
        <ul class="problems" aria-label={say("import.problems")}>
          {#each imported as problem}
            <li>{problem.message}</li>
          {/each}
        </ul>
      {/if}
      <button type="button" onclick={() => (imported = null)}>{say("news.close")}</button>
    </div>
  {/if}
  {#if failure}
    <!-- Another document was asked for and could not be had: this one stays. -->
    <div class="toast" role="alert">
      {say("start.failed", { why: failure })}
      <button type="button" onclick={() => (failure = null)}>{say("news.close")}</button>
    </div>
  {/if}
{:else}
  <StartScreen
    title={say("start.title")}
    lead={say("start.lead")}
    actions={[
      { name: say("start.new"), icon: "newFile", run: create, shortcut: "Mod+N" },
      { name: say("start.open"), icon: "file", run: choose, shortcut: "Mod+O" },
      { name: say("start.openFolder"), icon: "folder", run: chooseFolder },
      { name: say("start.import"), icon: "import", run: importFile },
      { name: say("openBibliography"), icon: "library", run: openLibrary },
      { name: say("start.join"), icon: "people", run: () => (joining = !joining) },
    ]}
    {lately}
    onopen={open}
    failure={failure && say("start.failed", { why: failure })}
    {name}
    onname={sign}
  >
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
  </StartScreen>
{/if}

{#if settings}
  <Settings {name} ondone={sign} />
{/if}

<style>
  form.join {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-4);
    margin-top: var(--space-6);
    padding: var(--space-5);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  form.join button {
    align-self: flex-end;
  }
  .problems {
    margin: 6px 0;
    padding-left: 1.2rem;
  }
</style>

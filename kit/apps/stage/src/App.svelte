<!--
  decker Stage: the start screen, or the window of the open presentation.

  The app can be started for a presentation: `decker stage /path/to/folder`, or, in a
  browser (development, tests), `?open=/path/to/folder` in the address of the page.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { receive } from "$ui/backend/handed";
  import { showLibrary } from "$ui/library/open.svelte";
  import Settings from "$ui/parts/Settings.svelte";
  import StartScreen from "$ui/parts/StartScreen.svelte";
  import { author, forget, nameOf, recent, remember, setAuthor } from "$ui/settings/settings";
  import { OpenPresentation } from "$ui/slides/open.svelte";
  import { importInto } from "$ui/session/openFile.svelte";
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

  /** Whether the open presentation was just made here. */
  let fresh = $state(false);

  async function open(path: string, made = false): Promise<void> {
    // A file of layouts holds no slide to show: it is for making a presentation that has its layouts.
    if (/\.dkl$/i.test(path)) return createFrom(path);
    failure = null;
    try {
      const opened = await OpenPresentation.open(backend, path, name, say("stage.notPresentation"));
      await presentation?.close();
      fresh = made;
      presentation = opened;
      remember(localStorage, path);
    } catch (error) {
      failure = reason(error);
      // A presentation that is gone is not offered again.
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
    await open(path, true);
  }

  /** Makes a new presentation with the layouts of a file (asked for when not given), where asked, and opens it. */
  async function createFrom(from?: string): Promise<void> {
    const layouts = from ?? (await backend.choosePresentation?.());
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
    await open(path, true);
  }

  /** Asks for a PowerPoint file and a folder, reads the file as a new presentation there, and opens it. */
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

  // The app may have been started for a presentation. `onMount` runs once, when this
  // component is first shown.
  onMount(async () => {
    const path = await backend.startDocument();
    if (path) await open(path);
    // The files a Mac hands over, now and later.
    stopReceiving = receive(backend.handed, {
      shown: () => presentation?.path ?? null,
      open,
      failed: (why) => (failure = why),
    });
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
    <Editor {backend} {presentation} {fresh} onopen={choose} oncreate={create} onopenat={(path) => void open(path)} {onmoved} onimport={importFile} onsettings={() => (settings = true)} onlayouts={() => createFrom()} />
  {/key}
  {#if imported}
    <div class="toast" role="status">
      {say("import.done")}
      {#if imported.length > 0}
        <ul class="problems" aria-label={say("import.problems")}>
          {#each imported as problem}<li>{problem.message}</li>{/each}
        </ul>
      {/if}
      <button type="button" onclick={() => (imported = null)}>{say("news.close")}</button>
    </div>
  {/if}
  {#if failure}
    <!-- Another presentation was asked for and could not be had: this one stays. -->
    <div class="toast" role="alert">
      {say("stage.failed", { why: failure })}
      <button type="button" onclick={() => (failure = null)}>{say("news.close")}</button>
    </div>
  {/if}
{:else}
  <StartScreen
    title={say("stage.title")}
    lead={say("stage.lead")}
    actions={[
      { name: say("stage.new"), icon: "newFile", run: create, shortcut: "Mod+N" },
      { name: say("stage.newFromLayouts"), icon: "layouts", run: () => createFrom() },
      { name: say("stage.open"), icon: "file", run: choose, shortcut: "Mod+O" },
      { name: say("stage.openFolder"), icon: "folder", run: chooseFolder },
      { name: say("stage.import"), icon: "import", run: importFile },
      { name: say("openBibliography"), icon: "library", run: openLibrary },
    ]}
    {lately}
    onopen={open}
    failure={failure && say("stage.failed", { why: failure })}
    {name}
    onname={sign}
  />
{/if}

{#if settings}
  <Settings {name} ondone={sign} />
{/if}

<style>
  .problems {
    margin: 6px 0;
    padding-left: 1.2rem;
  }
</style>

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
  import Busy from "$ui/parts/Busy.svelte";
  import ImportNotice from "$ui/parts/ImportNotice.svelte";
  import LeaveBox from "$ui/parts/LeaveBox.svelte";
  import Settings from "$ui/parts/Settings.svelte";
  import { fileAt, importedName } from "$ui/backend/files";
  import StartScreen from "$ui/parts/StartScreen.svelte";
  import { author, forget, knownAuthor, nameOf, recent, remember, setAuthor, shareAuthor } from "$ui/settings/settings";
  import { OpenPresentation } from "$ui/slides/open.svelte";
  import { Leaving } from "$ui/session/leaving.svelte";
  import { importInto } from "$ui/session/openFile.svelte";
  import { createWithLayouts } from "$ui/slides/reuse.svelte";
  import type { Diagnostic } from "$ui/wire/Diagnostic";
  import { say } from "$ui/words/words";
  import type { PanelWindows } from "$ui/panels/windows";
  import Editor from "./Editor.svelte";

  interface Props {
    backend: Backend;
    /** How the panel of the notations gets a window of its own. */
    windows: PanelWindows;
  }
  let { backend, windows }: Props = $props();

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

  /** Asks about unsaved changes before the window leaves its presentation. */
  const leaving = new Leaving();

  /** Opens the presentation at a path, in place of the one that is open. */
  async function open(path: string): Promise<void> {
    // A file of layouts holds no slide to show: it is for making a presentation that has its layouts.
    if (/\.dkl$/i.test(path)) return createFrom(path);
    // It is open already, with what was typed in it.
    if (path === presentation?.path) return;
    await leaving.leave(presentation, () => show(path));
  }

  /** What takes long enough to be said: a file being opened or imported. */
  let busy: string | null = $state(null);

  /** Shows the presentation at a path; the one the window leaves is closed once this one is there. */
  async function show(path: string, made = false): Promise<void> {
    failure = null;
    busy = say("start.opening", { name: nameOf(path) });
    try {
      const opened = await OpenPresentation.open(backend, path, name, say("stage.notPresentation"));
      await leaving.close(presentation);
      fresh = made;
      presentation = opened;
      remember(localStorage, path);
    } catch (error) {
      failure = reason(error);
      // A presentation that is gone is not offered again.
      forget(localStorage, path, failure);
    }
    busy = null;
    lately = recent(localStorage);
  }

  /** Closes the presentation and shows the start screen. */
  async function close(): Promise<void> {
    await leaving.leave(presentation, async () => {
      await leaving.close(presentation);
      presentation = null;
      failure = imported = null;
    });
  }

  // The file boxes open on the folder of what is shown.
  $effect(() => backend.shows?.(presentation?.path ?? null));

  // The window has the name of its presentation while it shows one (Editor.svelte).
  $effect(() => {
    if (!presentation) window.document.title = say("stage.title");
  });

  // The button that closes the window of the app asks too, and so does quitting. It is listened to only while there is
  // something to ask: a page that does not answer must not keep its window open.
  $effect(() => {
    if (!presentation?.unsaved) return;
    return backend.onCloseAsked?.(async () => {
      await close();
      return presentation === null;
    });
  });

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
    if (path) await leaving.leave(presentation, () => createAt(path));
  }

  /** Makes a new presentation at a path, and shows it. */
  async function createAt(path: string): Promise<void> {
    failure = null;
    try {
      // Without a title: the first slide says "Click to add a title", and what is typed there names the presentation.
      await OpenPresentation.create(backend, path, "", say("stage.defaultTheme"));
    } catch (error) {
      failure = reason(error);
      return;
    }
    await show(path, true);
  }

  /** Makes a new presentation with the layouts of a file (asked for when not given), where asked, and opens it. */
  async function createFrom(from?: string): Promise<void> {
    const layouts = from ?? (await backend.choosePresentation?.());
    if (!layouts) return;
    const path = await backend.chooseNewDocument();
    if (!path) return;
    await leaving.leave(presentation, async () => {
      failure = null;
      try {
        await createWithLayouts(backend, path, "", layouts);
      } catch (error) {
        failure = reason(error);
        return;
      }
      await show(path, true);
    });
  }

  /** Asks for a PowerPoint file and a folder, reads the file as a new presentation there, and opens it. */
  async function importFile(): Promise<void> {
    const source = await backend.chooseImport();
    if (!source) return;
    const path = await backend.chooseNewDocument(importedName(source), say("file.saveAs"));
    if (path) await leaving.leave(presentation, () => importAt(source, path));
  }

  /** Reads a PowerPoint file as a new presentation at a path, and shows it. */
  async function importAt(source: string, path: string): Promise<void> {
    failure = null;
    busy = say("import.doing", { name: fileAt(source) });
    try {
      const problems = await importInto(backend, source, path);
      await show(path);
      imported = problems;
    } catch (error) {
      failure = reason(error);
    }
    busy = null;
  }

  /** Keeps the name of the person, and signs with it from now on. */
  function sign(as: string): void {
    settings = false;
    setAuthor(localStorage, as);
    name = author(localStorage);
    void shareAuthor(backend, name);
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
    name = await knownAuthor(backend, localStorage);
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
    if (presentation?.unsaved) event.preventDefault();
  }}
/>

{#if presentation}
  <!-- The key makes a fresh editor for another presentation. -->
  {#key presentation.session}
    <Editor {backend} {presentation} {windows} {fresh} onopen={choose} oncreate={create} onopenat={(path) => void open(path)} onclose={() => void close()} {onmoved} onimport={importFile} onsettings={() => (settings = true)} onlayouts={() => createFrom()} />
  {/key}
  {#if imported}
    <ImportNotice {imported} now={presentation.diagnostics}
      offer={{ code: "pptx.typed-numbers", label: say("shareRepeated"), run: () => presentation?.run({ type: "ShareRepeated" }) }}
      onclose={() => (imported = null)} />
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

{#if busy}{#key busy}<Busy text={busy} />{/key}{/if}
<LeaveBox {leaving} />
{#if settings}
  <Settings {name} ondone={sign} />
{/if}

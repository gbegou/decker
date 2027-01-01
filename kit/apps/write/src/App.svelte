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
  import { Leaving } from "$ui/session/leaving.svelte";
  import KeyFields from "$ui/parts/KeyFields.svelte";
  import Busy from "$ui/parts/Busy.svelte";
  import ImportNotice from "$ui/parts/ImportNotice.svelte";
  import LeaveBox from "$ui/parts/LeaveBox.svelte";
  import Settings from "$ui/parts/Settings.svelte";
  import { fileAt, fileNameOf, importedName } from "$ui/backend/files";
  import StartScreen from "$ui/parts/StartScreen.svelte";
  import { author, forget, knownAuthor, nameOf, recent, remember, setAuthor, shareAuthor } from "$ui/settings/settings";
  import type { Diagnostic } from "$ui/wire/Diagnostic";
  import { inLanguage, templatesOf } from "$ui/macros/extensions";
  import type { TemplateEntry } from "$ui/wire/TemplateEntry";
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

  /** Asks about unsaved changes before the window leaves its document. */
  const leaving = new Leaving();

  /** Opens the document at a path, in place of the one that is open. */
  async function open(path: string): Promise<void> {
    // It is open already, with what was typed in it.
    if (path === document?.path) return;
    await leaving.leave(document, () => show(path));
  }

  /** What takes long enough to be said: a file being opened or imported. */
  let busy: string | null = $state(null);

  /** Shows the document at a path; the one the window leaves is closed once this one is there. */
  async function show(path: string): Promise<void> {
    failure = null;
    busy = say("start.opening", { name: nameOf(path) });
    try {
      const opened = await OpenDocument.open(backend, path, name, say("start.notDocument"));
      await leaving.close(document);
      document = opened;
      // The start screen, when it shows again, has nothing open.
      templates = null;
      joining = false;
      // A chapter opened from its document is not one more document opened lately.
      if (!isAlone(location.search) || !opened.chapter) remember(localStorage, path);
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      report("open", `${path}: ${failure}`);
      // A document that is gone is not offered again.
      forget(localStorage, path, failure);
    }
    busy = null;
    lately = recent(localStorage);
  }

  /** Closes the document and shows the start screen. */
  async function close(): Promise<void> {
    await leaving.leave(document, async () => {
      await leaving.close(document);
      document = null;
      failure = imported = null;
    });
  }

  /** Whether the file has all that the window shows, once the person was asked to save it. */
  const saved = async (): Promise<boolean> => !!document && leaving.saved(document);

  /** The Close command: the window of a chapter, made for it alone, goes with it. */
  async function closeFile(): Promise<void> {
    await close();
    if (!document && isAlone(location.search)) await documents.closeThis();
  }

  // The file boxes open on the folder of what is shown.
  $effect(() => backend.shows?.(document?.path ?? null));

  // The window has the name of its document while it shows one (Editor.svelte).
  $effect(() => {
    if (!document) window.document.title = say("start.title");
  });

  // The button that closes the window of the app asks too, and so does quitting. It is listened to only while there is
  // something to ask: a page that does not answer must not keep its window open.
  $effect(() => {
    if (!document?.unsaved) return;
    return backend.onCloseAsked?.(async () => {
      await close();
      return document === null;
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

  /** Asks for a folder and opens it as a document. */
  async function chooseFolder(): Promise<void> {
    const path = await backend.chooseFolder();
    if (path) await open(path);
  }

  /** The templates of the extensions, once the person asked for them on the start screen. */
  let templates: TemplateEntry[] | null = $state.raw(null);

  /** Shows the templates under the actions of the start screen, or hides them. */
  async function listTemplates(): Promise<void> {
    templates = templates ? null : await askTemplates();
  }

  async function askTemplates(): Promise<TemplateEntry[]> {
    const reply = await backend.call({ type: "Extensions" });
    return reply.type === "Extensions" ? templatesOf(reply.value) : [];
  }

  /** The name to propose for a document from a template: that of the template, as the person reads it. */
  async function nameFrom(template: string): Promise<string | undefined> {
    const found = (templates ?? (await askTemplates())).find((one) => one.id === template);
    return found && fileNameOf(inLanguage(found).name);
  }

  /** Asks where, makes a new document there, or an exam, or one from a template, and opens it. */
  async function create(exam = false, template?: string): Promise<void> {
    const path = await backend.chooseNewDocument(template ? await nameFrom(template) : exam ? say("file.exam") : undefined);
    if (path) await leaving.leave(document, () => createAt(path, exam, template));
  }

  /** Makes a new document at a path, and shows it. */
  async function createAt(path: string, exam: boolean, template?: string): Promise<void> {
    failure = null;
    try {
      // The document starts with the name of its file as its title.
      await OpenDocument.create(backend, path, nameOf(path), exam, template);
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      report("open", `a new document: ${failure}`);
      return;
    }
    await show(path);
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
    const path = await backend.chooseNewDocument(importedName(source), say("file.saveAs"));
    if (path) await leaving.leave(document, () => importAt(source, path));
  }

  /** Reads a file of another format as a new document at a path, and shows it. */
  async function importAt(source: string, path: string): Promise<void> {
    failure = null;
    busy = say("import.doing", { name: fileAt(source) });
    try {
      const problems = await importInto(backend, source, path);
      await show(path);
      imported = problems;
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
    busy = null;
  }

  /** Whether the person is saying which shared document to join. */
  let joining = $state(false);
  /** Where the document to join is shared. */
  let place = $state("");
  /** What opens the shared place, when it asks. */
  let key = $state({ name: "", secret: "" });
  /** Whether the shared place asked who is there. */
  let needsKey = $state(false);

  /** Whether the shared document is being read, or copied. */
  let fetching = $state(false);

  /** Asks where to put it, under its own name, copies a shared document there, and opens it. */
  async function join(): Promise<void> {
    failure = null;
    fetching = true;
    let path: string | null;
    try {
      const name = await OpenDocument.sharedName(backend, place, key);
      needsKey = name === null;
      if (name === null) return;
      path = await backend.chooseNewDocument(name, say("file.saveAs"));
      if (!path) return;
      needsKey = (await OpenDocument.join(backend, place, path, key)) === "NeedsKey";
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      return;
    } finally {
      fetching = false;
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
    void shareAuthor(backend, name);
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
    name = await knownAuthor(backend, localStorage);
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
    if (document?.unsaved) event.preventDefault();
  }}
/>

<!-- What "New from template…" and "Join shared document…" open under their button. -->
{#snippet templateList()}
  <ul class="templates" aria-label={say("start.template")}>
    {#each templates as template (template.id)}
      {@const { name, description } = inLanguage(template)}
      <li>
        <button type="button" data-template={template.id} onclick={() => void create(false, template.id)}>{name}</button>
        <span>{description}</span>
      </li>
    {/each}
  </ul>
{/snippet}
{#snippet joinForm()}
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
    <button type="submit" class="main" disabled={place.trim() === "" || fetching}>{say("start.joinGo")}</button>
  </form>
{/snippet}

{#if document}
  <!-- The key makes a fresh editor for another document. -->
  {#key document.session}
    <Editor {backend} {document} {windows} {documents} onopen={choose} oncreate={(exam, template) => void create(exam, template)} onopenat={(path) => void open(path)} onclose={() => void closeFile()} onsaved={saved} {onmoved} onimport={importFile} onsettings={() => (settings = true)} />
  {/key}
  {#if imported}
    <ImportNotice {imported} now={document.diagnostics} onclose={() => (imported = null)} />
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
      { name: say("start.new"), icon: "newFile", run: () => void create(), shortcut: "Mod+N" },
      { name: say("newExam"), icon: "newFile", run: () => void create(true) },
      { name: say("start.template"), icon: "newFile", run: () => void listTemplates(), under: templates && templateList },
      { name: say("start.open"), icon: "file", run: choose, shortcut: "Mod+O" },
      { name: say("start.openFolder"), icon: "folder", run: chooseFolder },
      { name: say("start.import"), icon: "import", run: importFile },
      { name: say("openBibliography"), icon: "library", run: openLibrary },
      { name: say("start.join"), icon: "people", run: () => (joining = !joining), under: joining && joinForm },
    ]}
    {lately}
    onopen={open}
    failure={failure && say("start.failed", { why: failure })}
    {name}
    onname={sign}
  />
{/if}

{#if busy}{#key busy}<Busy text={busy} />{/key}{/if}
<LeaveBox {leaving} />
{#if settings}
  <Settings {name} ondone={sign} />
{/if}

<style>
  .templates {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .templates span {
    display: block;
    margin-top: var(--space-2);
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  form.join {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-4);
    padding: var(--space-5);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  form.join button {
    align-self: flex-end;
  }
</style>

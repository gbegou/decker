<!--
  The window of an open document: toolbar, outline, pages, remarks, status bar.

  The parts come from the shared front end (kit/apps/ui); this file only says which
  ones decker Write shows and where.
-->
<script lang="ts">
  import type { Backend } from "$ui/backend/backend";
  import type { OpenDocument } from "$ui/document/open.svelte";
  import Outline from "$ui/parts/Outline.svelte";
  import Pages from "$ui/parts/Pages.svelte";
  import Palette from "$ui/parts/Palette.svelte";
  import Remarks from "$ui/parts/Remarks.svelte";
  import ShapePicker from "$ui/parts/ShapePicker.svelte";
  import Source from "$ui/parts/Source.svelte";
  import StatusBar from "$ui/parts/StatusBar.svelte";
  import Toolbar from "$ui/parts/Toolbar.svelte";
  import { say } from "$ui/words/words";
  import { commandsOf, type Window } from "./commands";

  interface Props {
    backend: Backend;
    document: OpenDocument;
    /** Asks which document and opens it instead of this one. */
    onopen: () => void;
  }
  let { backend, document, onopen }: Props = $props();

  /** The pages component, to give it the keyboard back after a click elsewhere. */
  let pages: Pages | undefined = $state();

  /** What the person set in this window. `$state` makes the toolbar follow it. */
  const view: Window = $state({
    zoom: 1,
    outline: true,
    remarks: false,
    source: false,
    palette: false,
    open: () => onopen(),
    exportPdf: () => void exportPdf(),
  });
  // The editor is made anew for another document (see App.svelte), so the document
  // of the first drawing is the document for good.
  // svelte-ignore state_referenced_locally
  const commands = commandsOf(document, view);

  async function exportPdf(): Promise<void> {
    const path = await backend.chooseTarget(`${document.name}.pdf`);
    if (!path) return;
    try {
      await document.exportPdf(path);
    } catch (error) {
      document.refused = String(error instanceof Error ? error.message : error);
    }
  }

  // The remarks panel opens by itself when the document has an error.
  $effect(() => {
    if (document.diagnostics.some((remark) => remark.severity === "Error")) view.remarks = true;
  });

  // The name of the document, with a dot when it is not saved, as the window's title.
  $effect(() => {
    window.document.title = `${document.modified ? "• " : ""}${document.name} — decker Write`;
  });
</script>

<div class="editor">
  <div class="bar">
    <Toolbar {commands} items={["open", "save", "exportPdf", "|", "undo", "redo", "|"]} />
    <ShapePicker {document} onwent={() => pages?.focus()} />
    <Toolbar
      {commands}
      items={[
        "|", "bold", "italic", "underline", "strike", "code", "clearStyle", "|",
        "zoomOut", "zoomIn", "|", "toggleOutline", "toggleSource", "toggleRemarks", "palette",
      ]}
      signs={{ bold: "B", italic: "I", underline: "U", strike: "S", code: "‹›", zoomOut: "−", zoomIn: "+" }}
    />
  </div>

  {#if document.recovery}
    <div class="question" role="alert">
      {say("recovery.question")}
      <button type="button" data-answer="take" onclick={() => document.recover(true)}>{say("recovery.take")}</button>
      <button type="button" data-answer="drop" onclick={() => document.recover(false)}>{say("recovery.drop")}</button>
    </div>
  {/if}
  {#if document.outside === "Conflict"}
    <div class="question" role="alert">
      {say("outside.conflict")}
      <button type="button" onclick={() => (document.outside = "Nothing")}>{say("outside.keep")}</button>
      <button type="button" onclick={() => document.reload()}>{say("outside.reload")}</button>
    </div>
  {:else if document.outside === "Reloaded"}
    <div class="question">
      {say("outside.reloaded")}
      <button type="button" onclick={() => (document.outside = "Nothing")}>OK</button>
    </div>
  {/if}

  <div class="middle">
    {#if view.outline}
      <aside><Outline {document} onwent={() => pages?.focus()} /></aside>
    {/if}
    {#if view.source}
      <section class="source"><Source {document} /></section>
    {/if}
    <main><Pages bind:this={pages} {document} zoom={view.zoom} {commands} /></main>
    {#if view.remarks}
      <aside class="right"><Remarks {document} onwent={() => pages?.focus()} /></aside>
    {/if}
  </div>

  <StatusBar {document} zoom={view.zoom} />

  {#if view.palette}
    <Palette
      {commands}
      onclose={() => {
        view.palette = false;
        pages?.focus();
      }}
    />
  {/if}
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .bar {
    display: flex;
    align-items: center;
    padding: 4px 8px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  .middle {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    flex: 1;
    min-width: 0;
  }
  .source {
    flex: 1;
    min-width: 0;
    border-right: 1px solid var(--line);
  }
  aside {
    width: 220px;
    flex: none;
    border-right: 1px solid var(--line);
  }
  aside.right {
    width: 280px;
    border-right: 0;
    border-left: 1px solid var(--line);
  }
  .question {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
    background: var(--accent-soft);
    border-bottom: 1px solid var(--line);
  }
  .question button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 3px 10px;
    cursor: pointer;
  }
</style>

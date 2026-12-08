<!--
  decker Write: the start screen, or the window of the open document.

  The app can be started for a document: `decker-write /path/to/folder`, or, in a
  browser (development, tests), `?open=/path/to/folder` in the address of the page.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { OpenDocument } from "$ui/document/open.svelte";
  import { say } from "$ui/words/words";
  import Editor from "./Editor.svelte";

  interface Props {
    backend: Backend;
  }
  let { backend }: Props = $props();

  /** The open document, if any. */
  let document: OpenDocument | null = $state(null);
  /** Why the last document could not be opened. */
  let failure: string | null = $state(null);

  /** The name that signs tracked changes and comments. A setting, later. */
  const author = localStorage.getItem("decker.author") ?? "";

  async function open(path: string): Promise<void> {
    failure = null;
    try {
      const opened = await OpenDocument.open(backend, path, author);
      await document?.close();
      document = opened;
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }

  async function choose(): Promise<void> {
    const path = await backend.chooseDocument();
    if (path) await open(path);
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
    <Editor {backend} {document} onopen={choose} />
  {/key}
{:else}
  <div class="start">
    <h1>{say("start.title")}</h1>
    <p>{say("start.lead")}</p>
    <button type="button" onclick={choose}>{say("start.open")}</button>
    {#if failure}
      <p class="failure" role="alert">{say("start.failed")} {failure}</p>
    {/if}
  </div>
{/if}

<style>
  .start {
    height: 100vh;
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
  p {
    margin: 0 0 12px;
    color: var(--ink-soft);
  }
  button {
    border: 0;
    border-radius: var(--radius);
    background: var(--accent);
    color: white;
    padding: 8px 18px;
    cursor: pointer;
  }
  .failure {
    color: var(--error);
    max-width: 60ch;
    text-align: center;
  }
</style>

<!--
  decker Talk: the start screen, the presenter's window, or the audience's window.

  A page with `?audience=<session>` in its address is the audience's window (opened by
  the presenter's). Otherwise the app can be started for a presentation:
  `decker-talk /path/to/folder`, or, in a browser (development, tests),
  `?open=/path/to/folder` in the address of the page.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { author, forget, nameOf, recent, remember } from "$ui/settings/settings";
  import { OpenPresentation } from "$ui/slides/open.svelte";
  import { say } from "$ui/words/words";
  import Audience from "./Audience.svelte";
  import Presenting from "./Presenting.svelte";
  import type { Windows } from "./windows";

  interface Props {
    backend: Backend;
    windows: Windows;
  }
  let { backend, windows }: Props = $props();

  const query = new URLSearchParams(location.search);
  /** The session the audience's window follows; `null` in the presenter's window. */
  const audience = query.get("audience");

  /** The open presentation, if any. */
  let presentation: OpenPresentation | null = $state(null);
  /** Why the last presentation could not be opened. */
  let failure: string | null = $state(null);
  /** The presentations opened lately, the last one first. */
  let lately = $state(recent(localStorage));

  /** The words of an error, whatever was thrown. */
  const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));

  async function open(path: string): Promise<void> {
    failure = null;
    try {
      const opened = await OpenPresentation.open(backend, path, author(localStorage), say("stage.notPresentation"));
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

  /** The talk is over: the presentation is closed, and the start screen shows. */
  async function end(): Promise<void> {
    const closing = presentation;
    presentation = null;
    await closing?.close();
  }

  // The app may have been started for a presentation. `onMount` runs once, when this
  // component is first shown.
  onMount(async () => {
    if (audience !== null) return;
    const path = await backend.startDocument();
    if (path) await open(path);
  });
</script>

{#if audience !== null}
  <Audience {backend} {windows} session={Number(audience)} folder={query.get("folder") ?? ""} />
{:else if presentation}
  {#key presentation.session}
    <Presenting
      {backend}
      {windows}
      {presentation}
      audienceAtStart={"__TAURI_INTERNALS__" in window}
      onend={() => void end()}
    />
  {/key}
{:else}
  <div class="start">
    <h1>{say("talk.title")}</h1>
    <p>{say("talk.lead")}</p>
    <button type="button" class="main" onclick={choose}>{say("talk.open")}</button>
    <button type="button" class="main" onclick={chooseFolder}>{say("talk.openFolder")}</button>
    {#if failure}
      <p class="failure" role="alert">{say("talk.failed")} {failure}</p>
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
  </div>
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
    max-width: 60ch;
    text-align: center;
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
  .failure {
    color: var(--error);
  }
</style>

<!--
  decker Talk: the start screen, the presenter's window, or the audience's window.

  A page with `?audience=<session>` in its address is the audience's window (opened by
  the presenter's). Otherwise the app can be started for a presentation or a PDF:
  `decker-talk /path/to/folder` or `decker-talk talk.pdf`, or, in a browser (development,
  tests), `?open=/path` in the address of the page. A file dropped on the window opens too.

  decker Stage starts it to present what it edits: `decker-talk --follow 3 --from 12` in the
  app (src-tauri/src/lib.rs), `?follow=3&from=12` in a browser. Talk then follows Stage's
  session, and at the end tells Stage the slide it stopped at, and goes.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { author, forget, nameOf, recent, remember } from "$ui/settings/settings";
  import type { Deck } from "$ui/talk/deck";
  import type { SlideId } from "$ui/wire/SlideId";
  import DiagnosisRow from "$ui/parts/diagnosis/DiagnosisRow.svelte";
  import { say } from "$ui/words/words";
  import Audience from "./Audience.svelte";
  import { followDeck, openDeck } from "./decks";
  import Presenting from "./Presenting.svelte";
  import { startFollowing } from "./tauri";
  import type { Windows } from "./windows";

  interface Props {
    backend: Backend;
    windows: Windows;
  }
  let { backend, windows }: Props = $props();

  const query = new URLSearchParams(location.search);
  /** The session the audience's window follows; `null` in the presenter's window. */
  const audience = query.get("audience");
  /** Whether the page runs inside the app. */
  const inApp = "__TAURI_INTERNALS__" in window;

  /** What is presented, if anything, with where it is and the slide to start from. */
  let shown: { deck: Deck; path: string; start: SlideId | null } | null = $state.raw(null);
  /** Whether Talk presents a session of decker Stage, which it leaves at the end. */
  let forStage = $state(false);
  /** Why the last presentation could not be opened. */
  let failure: string | null = $state(null);
  /** The presentations opened lately, the last one first. */
  let lately = $state(recent(localStorage));

  /** The words of an error, whatever was thrown. */
  const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));

  async function open(path: string): Promise<void> {
    if (forStage) return;
    failure = null;
    try {
      const deck = await openDeck(backend, path, author(localStorage), say("stage.notPresentation"));
      await shown?.deck.close();
      shown = { deck, path, start: null };
      remember(localStorage, path);
    } catch (error) {
      failure = reason(error);
      // A presentation that is gone is not offered again.
      forget(localStorage, path);
    }
    lately = recent(localStorage);
  }

  /** Presents the session decker Stage holds, from a slide. */
  async function follow(session: number, start: SlideId | null): Promise<void> {
    forStage = true;
    try {
      const deck = await followDeck(backend, session);
      shown = { deck, path: deck.name, start };
    } catch (error) {
      failure = reason(error);
    }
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

  /**
   * The talk is over: what was opened is closed, and the start screen shows. A talk given for
   * decker Stage tells Stage where it stopped, and the app goes.
   */
  async function end(slide: SlideId | null): Promise<void> {
    const closing = shown;
    shown = null;
    if (forStage && closing) {
      await backend.call({ type: "Tell", value: { session: closing.deck.session, request: { type: "Presented", value: { slide } } } });
      await closing.deck.close();
      windows.finish();
      return;
    }
    await closing?.deck.close();
  }

  /** Stops hearing the files dropped on the window. */
  let stopDrop = () => {};
  onDestroy(() => stopDrop());

  // The app may have been started for a presentation, or by decker Stage. `onMount` runs
  // once, when this component is first shown.
  onMount(async () => {
    if (audience !== null) return;
    // A file dropped on the window is opened (a PDF, a presentation's file or folder).
    stopDrop = windows.onDrop((path) => void open(path));
    const stage = inApp ? await startFollowing() : null;
    const followed = stage?.session ?? (query.has("follow") ? Number(query.get("follow")) : null);
    if (followed !== null) {
      const from = stage ? stage.slide : query.has("from") ? Number(query.get("from")) : null;
      await follow(followed, from);
      return;
    }
    const path = await backend.startDocument();
    if (path) await open(path);
  });
</script>

{#if audience !== null}
  <Audience {backend} {windows} session={Number(audience)} folder={query.get("folder") ?? ""} />
{:else if shown}
  {#key shown.deck}
    <Presenting
      {backend}
      {windows}
      deck={shown.deck}
      path={shown.path}
      startSlide={shown.start}
      audienceAtStart={inApp}
      onend={(slide) => void end(slide)}
    />
  {/key}
{:else}
  <div class="start">
    <h1>{say("talk.title")}</h1>
    <p>{say("talk.lead")}</p>
    <button type="button" class="main" onclick={choose}>{say("talk.open")}</button>
    <button type="button" class="main" onclick={chooseFolder}>{say("talk.openFolder")}</button>
    <p class="drop">{say("talk.dropHere")}</p>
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
    <DiagnosisRow />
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
  .drop {
    font-size: 12px;
  }
  .failure {
    color: var(--error);
  }
</style>

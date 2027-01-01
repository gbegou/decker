<!--
  decker Talk: the start screen, the presenter's window, or the audience's window.

  A page with `?audience=<session>` in its address is the audience's window (opened by
  the presenter's). Otherwise the app can be started for a presentation or a PDF:
  `decker talk /path/to/folder` or `decker talk talk.pdf`, or, in a browser (development,
  tests), `?open=/path` in the address of the page. A file dropped on the window opens too.

  decker Stage starts it to present what it edits: `decker talk --follow 3 --from 12` in the
  app (kit/crates/decker/src/apps/talk.rs), `?follow=3&from=12` in a browser. Talk then follows Stage's
  session, and at the end tells Stage the slide it stopped at, and goes.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { receive } from "$ui/backend/handed";
  import StartScreen from "$ui/parts/StartScreen.svelte";
  import { knownAuthor, forget, recent, remember } from "$ui/settings/settings";
  import type { Deck } from "$ui/talk/deck";
  import type { SlideId } from "$ui/wire/SlideId";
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
      const deck = await openDeck(backend, path, await knownAuthor(backend, localStorage), say("stage.notPresentation"));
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

  // The file boxes open on the folder of what is shown.
  $effect(() => backend.shows?.(shown?.path ?? null));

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
  /** Stops hearing the files the system hands over. */
  let stopReceiving = () => {};
  onDestroy(() => stopReceiving());

  /** Opens the files a Mac hands over, now and later. A talk given for decker Stage keeps its window. */
  function receiveFiles(): void {
    stopReceiving = receive(backend.handed, {
      shown: () => shown?.path ?? (forStage ? "" : null),
      open,
      failed: (why) => (failure = why),
    });
  }

  // The app may have been started for a presentation, or by decker Stage. `onMount` runs
  // once, when this component is first shown.
  onMount(async () => {
    if (audience !== null) return;
    // A file dropped on the window is opened (a PDF, a presentation's file or folder).
    stopDrop = windows.onDrop((path) => void open(path));
    const stage = inApp ? await startFollowing() : null;
    const followed = stage?.session ?? (query.has("follow") ? Number(query.get("follow")) : null);
    if (followed !== null) {
      forStage = true;
      receiveFiles();
      const from = stage ? stage.slide : query.has("from") ? Number(query.get("from")) : null;
      await follow(followed, from);
      return;
    }
    const path = await backend.startDocument();
    if (path) await open(path);
    receiveFiles();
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
  <StartScreen
    title={say("talk.title")}
    lead={say("talk.lead")}
    actions={[
      { name: say("talk.open"), icon: "file", run: choose, shortcut: "Mod+O" },
      { name: say("talk.openFolder"), icon: "folder", run: chooseFolder },
    ]}
    {lately}
    onopen={open}
    failure={failure && say("talk.failed", { why: failure })}
    hint={say("talk.dropHere")}
  />
{/if}

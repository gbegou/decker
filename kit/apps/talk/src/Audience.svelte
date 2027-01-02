<!--
  The audience's window of decker Talk: what the presenter shows, as large as fits, black
  around, nothing else; a white or black screen, the pointer and the ink over it. It follows
  the session the presenter's window opened (its number is in the address, `?audience=3`):
  see ui/src/talk/following.svelte.ts. Slides come in as their transitions say; videos play
  where the app can reach their files. A PDF's pages come the same way, from the host.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import TalkScreen from "$ui/parts/talk/TalkScreen.svelte";
  import type { Moment } from "$ui/slides/present";
  import type { Deck } from "$ui/talk/deck";
  import { Following } from "$ui/talk/following.svelte";
  import { placeKey } from "$ui/talk/ink";
  import { PdfDeck } from "$ui/talk/pdfDeck.svelte";
  import type { InkPlace } from "$ui/wire/InkPlace";
  import type { SessionId } from "$ui/wire/SessionId";
  import type { Showing } from "$ui/wire/Showing";
  import { say } from "$ui/words/words";
  import { deckOfFollowed } from "./decks";
  import { passKey } from "./passedKeys";
  import type { Windows } from "./windows";

  interface Props {
    backend: Backend;
    windows: Windows;
    /** The presenter's session. */
    session: SessionId;
    /** The folder of the presentation, where its videos are. */
    folder: string;
  }
  let { backend, windows, session, folder }: Props = $props();

  let following = $state<Following | null>(null);
  let deck = $state<Deck | null>(null);
  let lost = $state(false);

  onMount(async () => {
    try {
      const started = await Following.start(backend, session);
      deck = await deckOfFollowed(backend, session, started.followed);
      following = started.following;
    } catch {
      lost = true;
    }
  });
  onDestroy(() => {
    following?.leave();
    void deck?.close();
  });

  /** The presenter's window does what a key asks. Once the talk is gone, Escape closes this window all the same. */
  function key(event: KeyboardEvent): void {
    if (!lost && !following?.closed) passKey(backend, session, event);
    else if (event.key === "Escape") windows.closeThisAudience();
  }

  /** The moment of what is shown: a page of a PDF stands where a slide would. */
  function momentOf(showing: Showing): Moment {
    return showing.type === "Slide" ? showing.value : { slide: showing.value.page, click: 0 };
  }

  /** Where the ink of what is shown is. */
  function placeOf(showing: Showing): InkPlace {
    return showing.type === "Slide" ? { type: "Slide", value: showing.value.slide } : { type: "Page", value: showing.value.page };
  }

  const presenting = $derived(following?.presenting ?? null);
  const moment = $derived(presenting ? momentOf(presenting.showing) : null);
  const strokes = $derived(presenting && following ? (following.ink.get(placeKey(placeOf(presenting.showing))) ?? []) : []);

  // A PDF shows the part of the page the presenter chose: the left half when the right is notes.
  $effect(() => {
    if (deck instanceof PdfDeck && presenting?.showing.type === "Page") deck.part = presenting.showing.value.part;
  });
</script>

<svelte:head><title>{say("talk.title")}</title></svelte:head>

<svelte:window onkeydown={key} onkeyup={key} />

<div class="audience" data-audience>
  {#if deck && presenting && moment}
    <TalkScreen
      name="audience"
      {deck}
      {moment}
      cover={presenting.cover}
      {strokes}
      pointer={presenting.pointer ?? null}
      transitions
      videoAddress={(source) => windows.fileAddress(session, folder, source)}
    />
  {:else}
    <p class="waiting">{lost || following?.closed ? say("talk.lost") : say("talk.waiting")}</p>
  {/if}
</div>

<style>
  /* What the audience sees: black around the slide, the pointer hidden. */
  .audience {
    position: fixed;
    inset: 0;
    background: var(--screen);
    cursor: none;
  }
  .waiting {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--screen-ink);
    cursor: default;
  }
</style>

<!--
  The presenter's window of decker Talk, once something is open: the presenter's view (from
  the shared front end), the keys of a speaker, the commands, the screens and the rehearsal.

  Each time what the audience is to see changes (the moment, a black or white screen, the
  pointer, a freeze), the host is told (`Talk.tell`), and the audience's window, which
  follows the same session, shows it. Ink is told stroke by stroke (`Talk.startStroke`…).
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { onMac } from "$ui/commands/shortcut";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import InkInput from "$ui/parts/talk/InkInput.svelte";
  import Overview from "$ui/parts/talk/Overview.svelte";
  import TalkScreen from "$ui/parts/talk/TalkScreen.svelte";
  import { dialog } from "$ui/parts/dialog";
  import Presenter from "$ui/parts/slides/Presenter.svelte";
  import { presentedSlides } from "$ui/slides/present";
  import { elapsed, lengthText } from "$ui/slides/timer";
  import { Talk } from "$ui/slides/talk.svelte";
  import type { Deck } from "$ui/talk/deck";
  import { letterCommand } from "$ui/talk/keys";
  import { PdfDeck } from "$ui/talk/pdfDeck.svelte";
  import { finished, keepTimes, keptTimes, lateBy, movedTo, rehearsing, type Rehearsal } from "$ui/talk/rehearsal";
  import { startAt } from "$ui/slides/present";
  import { PresentationDeck } from "$ui/talk/presentationDeck.svelte";
  import EditionMenu from "$ui/parts/EditionMenu.svelte";
  import type { SlideId } from "$ui/wire/SlideId";
  import { say, told } from "$ui/words/words";
  import { commandOfKey, commandsOf, type Window } from "./commands";
  import { hearPassedKeys } from "./passedKeys";
  import { Screens } from "./screens.svelte";
  import TalkHelp from "./TalkHelp.svelte";
  import type { Windows } from "./windows";

  interface Props {
    backend: Backend;
    windows: Windows;
    deck: Deck;
    /** Where the deck is: the rehearsal's times are kept under it. */
    path: string;
    /** The slide to start from; `null` for the first. */
    startSlide: SlideId | null;
    /** Whether the audience's window opens by itself (in the app; a browser would block it). */
    audienceAtStart: boolean;
    /** Called when the speaker ends the talk, with the slide shown last. */
    onend: (slide: SlideId | null) => void;
  }
  let { backend, windows, deck, path, startSlide, audienceAtStart, onend }: Props = $props();

  // The window is made anew for another deck (see App.svelte), so the deck of the first
  // drawing is the deck for good.
  // svelte-ignore state_referenced_locally
  const talk = new Talk(backend, deck);
  // svelte-ignore state_referenced_locally
  const screens = new Screens(windows);
  // svelte-ignore state_referenced_locally
  const pdf = deck instanceof PdfDeck ? deck : null;
  // svelte-ignore state_referenced_locally
  const slides = deck instanceof PresentationDeck ? deck : null;
  /** Whether the list of the editions is open. */
  let choosing = $state(false);
  /** Where the times of the rehearsals are kept: each edition has its own. */
  const timesOf = () => (slides?.source.presented ? `${path}#${slides.source.presented}` : path);

  /** The rehearsal going on, if one is; and the times of the last one kept. */
  let rehearsal = $state.raw<Rehearsal | null>(null);
  // svelte-ignore state_referenced_locally
  let planned = $state.raw<number[]>(keptTimes(localStorage, timesOf()));
  /** The times of a rehearsal just finished, shown until closed. */
  let rehearsed = $state.raw<number[] | null>(null);
  let help = $state(false);
  /**
   * Whether the screens are known. Until then nothing of the talk is drawn: with one screen the
   * audience is looking at this window, and must not see the presenter's view (the notes) before
   * it gives way to the slide.
   */
  let placed = $state(false);
  /**
   * When the pointer's key went down, and where the pointer was then: a short press that did
   * not point takes the laser; a longer one, or one the mouse moved during, points while held.
   */
  let pointerDown = 0;
  let pointedAt: unknown = null;

  const view: Window = $state({
    notesSize: 18,
    overview: false,
    presenterShown: true,
    openAudience: () => windows.openAudience(deck.session, deck.folder, screens.audience),
    swapScreens: () => void screens.swap(deck.session, deck.folder),
    end: () => {
      windows.closeAudience();
      talk.forgetInk();
      onend(talk.moment?.slide ?? null);
    },
    chooseEdition: () => (choosing = true),
    hasEditions: () => slides !== null,
    help: () => (help = !help),
  });
  const commands = commandsOf(talk, view);
  commands.add(
    { id: "talkHalves", run: () => pdf && (pdf.part = pdf.part === "Left" ? "Whole" : "Left"), enabled: () => pdf !== null, active: () => pdf?.part === "Left" },
    { id: "talkRehearse", run: () => toggleRehearsal(), active: () => rehearsal !== null },
  );

  // The diagnostics say where the talk is; with one screen, the audience sees this window, and
  // nothing of the diagnosis shows over the slides.
  $effect(() =>
    diagnosis()?.describing(() => [
      `talk: a ${deck.kind}, moment ${talk.rank + 1} of ${talk.moments.length}, cover ${talk.cover}, ${talk.frozen ? "frozen" : "not frozen"}, tool ${talk.tool}`,
      `refused last: ${talk.refused ?? "nothing"}`,
    ]),
  );
  $effect(() => {
    const shown = diagnosis();
    if (shown) shown.hidden = !view.presenterShown;
  });
  onDestroy(() => {
    const shown = diagnosis();
    if (shown) shown.hidden = false;
  });

  // The host is told of every moment, for the audience's window.
  $effect(() => talk.tell());
  // The talk starts on the slide asked, once the deck has come (only once).
  let started = false;
  $effect(() => {
    if (started || !deck.ready || talk.moments.length === 0) return;
    started = true;
    if (startSlide !== null) talk.show(startSlide);
  });
  // A rehearsal counts the time of each slide.
  $effect(() => {
    const number = talk.place?.number ?? null;
    if (rehearsal) rehearsal = movedTo(rehearsal, Date.now(), number);
  });

  onMount(async () => {
    // The talk starts when the window does: the timer runs from now.
    talk.toggleTimer(Date.now());
    await screens.load();
    // With one screen, the window shows what the audience sees (V shows the presenter's view).
    if (screens.oneScreen) view.presenterShown = false;
    placed = true;
    if (audienceAtStart) screens.place(deck.session, deck.folder);
  });
  onDestroy(() => windows.closeAudience());
  // The keys pressed in the audience's window come here.
  // svelte-ignore state_referenced_locally
  onDestroy(hearPassedKeys(backend, deck.session));

  /** Presents another edition, from the slide shown when it has it, else from its first. */
  async function presentEdition(id: string): Promise<void> {
    const here = talk.moment?.slide ?? null;
    try {
      await slides?.source.presentEdition(id === "talk" ? null : id);
    } catch (error) {
      talk.refused = error instanceof Error ? error.message : String(error);
      return;
    }
    talk.rank = startAt(talk.moments, here);
    talk.before = null;
    rehearsal = null;
    planned = keptTimes(localStorage, timesOf());
  }

  /** Starts a rehearsal, or ends it and keeps its times. */
  function toggleRehearsal(): void {
    if (rehearsal === null) {
      rehearsal = rehearsing(Date.now(), talk.place?.number ?? null);
      talk.resetTimer(Date.now());
      talk.toggleTimer(Date.now());
      return;
    }
    const times = finished(rehearsal, Date.now());
    rehearsal = null;
    keepTimes(localStorage, timesOf(), times);
    planned = times;
    rehearsed = times;
  }

  /** How the talk stands against the last rehearsal, on the slide shown. */
  const pace = $derived.by(() => {
    const number = talk.place?.number;
    if (rehearsal || !number || planned.length === 0) return null;
    const late = lateBy(planned, number, elapsed(talk.timer, Date.now()));
    return { planned: planned[number - 1] ?? 0, late };
  });

  /** Escape: the tool is put down first, the overview closed; with nothing in hand, the talk ends. */
  function escape(): void {
    if (view.overview) view.overview = false;
    else if (talk.tool !== "none") talk.tool = "none";
    else commands.get("talkEnd").run();
  }

  function keyDown(event: KeyboardEvent): void {
    // A box over the window has the keyboard: Escape closes it and does not end the talk.
    if (help || rehearsed || choosing) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.key === "F1") {
      if (commands.press(event, onMac())) event.preventDefault();
      return;
    }
    const target = event.target as HTMLElement;
    if (target.matches("input, textarea, select")) return;
    if (event.key === "l" || event.key === "L") {
      if (!event.repeat) {
        pointerDown = Date.now();
        pointedAt = talk.pointer;
      }
      // Held: the audience sees the pointer until the key is let go.
      talk.holding = true;
      event.preventDefault();
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      escape();
      return;
    }
    const letter = letterCommand(event.key);
    if (letter) {
      event.preventDefault();
      commands.get(letter).run();
      return;
    }
    const key = talk.read(event.key);
    if (key === null) return;
    event.preventDefault();
    const command = commandOfKey(key);
    if (command) commands.get(command).run();
  }

  function keyUp(event: KeyboardEvent): void {
    if (event.key !== "l" && event.key !== "L") return;
    talk.holding = false;
    // A short press, the mouse still, takes the laser (or puts it down).
    if (Date.now() - pointerDown < 300 && talk.pointer === pointedAt) talk.toggleTool("laser");
  }

  $effect(() => {
    window.document.title = `${deck.name} — ${say("talk.title")}`;
  });
</script>

<svelte:window onkeydown={keyDown} onkeyup={keyUp} onblur={() => (talk.holding = false)} />

{#if deck.ready && talk.moments.length === 0}
  <div class="empty always-dark" role="alert">
    {say("talk.noSlides")}
    <button type="button" onclick={() => commands.get("talkEnd").run()}>{say("talkEnd")}</button>
  </div>
{:else if !placed}
  <div class="alone"></div>
{:else if !view.presenterShown}
  <!-- One screen: the window is the audience's screen; the pen still draws on it. -->
  <div class="alone" data-one-screen>
    <TalkScreen name="alone" {deck} moment={talk.audience} cover={talk.cover} strokes={talk.audienceStrokes} pointer={talk.shownPointer} transitions>
      {#snippet over()}
        <InkInput {talk} links={[]} onlink={() => {}} />
      {/snippet}
    </TalkScreen>
  </div>
  <!-- With one screen the audience sees the grid too: a slide it hides could not be found. -->
  {#if view.overview}
    <div class="always-dark">
      <Overview
        {deck}
        slides={presentedSlides(talk.moments)}
        current={talk.moment?.slide ?? null}
        onchoose={(slide) => {
          talk.show(slide);
          view.overview = false;
        }}
        onclose={() => (view.overview = false)}
      />
    </div>
  {/if}
{:else}
  <Presenter
    {talk}
    {commands}
    notesSize={view.notesSize}
    overview={view.overview}
    oncloseoverview={() => (view.overview = false)}
    onaddress={(address) => void backend.call({ type: "OpenAddress", value: { address } })}
    items={[
      "talkPrevious", "talkNext", "|", "talkBlack", "talkWhite", "talkFreeze", "|", "timerToggle", "timerReset", "|",
      "notesSmaller", "notesLarger", "|", ...(pdf ? (["talkHalves"] as const) : []), ...(slides ? (["talkEdition"] as const) : []), "talkRehearse", "openAudience", "swapScreens",
      "talkHelp", "talkEnd",
    ]}
    named={["talkBlack", "talkWhite", "talkFreeze", "talkEdition", "talkEnd"]}
  >
    {#snippet status()}
      {#if talk.refused}<span class="refused" role="alert">{told(talk.refused)}</span>{/if}
      {#if rehearsal}
        <span class="badge" data-rehearsing>{say("talk.rehearsing")}</span>
      {:else if pace}
        <span class="pace" data-pace data-tip={say("talk.planned", { time: lengthText(pace.planned) })}>
          {#if Math.abs(pace.late) < 1000}{say("talk.onTime")}
          {:else}{say(pace.late > 0 ? "talk.behind" : "talk.ahead", { time: lengthText(Math.abs(pace.late)) })}{/if}
        </span>
      {/if}
    {/snippet}
  </Presenter>
{/if}

{#if rehearsed}
  <div class="veil always-dark" role="dialog" aria-label={say("talk.rehearsal.title")} data-rehearsal use:dialog={() => (rehearsed = null)}>
    <div class="dialog page">
      <h2>{say("talk.rehearsal.title")}</h2>
      <p>{say("talk.rehearsal.total", { time: lengthText(rehearsed.reduce((sum, time) => sum + time, 0)) })}</p>
      <ol>
        {#each rehearsed as time, rank (rank)}
          <li>{say("talk.rehearsal.slide", { number: rank + 1 })}: {lengthText(time)}</li>
        {/each}
      </ol>
      <div class="actions">
        <button type="button" class="main" data-first onclick={() => (rehearsed = null)}>{say("talk.rehearsal.done")}</button>
      </div>
    </div>
  </div>
{/if}

{#if choosing && slides}
  <div class="always-dark">
    <EditionMenu
      slides
      find={() => Promise.resolve(slides.editions)}
      chosen={slides.source.presented ?? "talk"}
      onchoose={(id) => void presentEdition(id)}
      isEmpty={(edition) => slides.isEmpty(edition)}
      x={window.innerWidth / 2 - 100}
      y={80}
      onclose={() => (choosing = false)}
    />
  </div>
{/if}

{#if help}
  <TalkHelp {commands} onclose={() => (help = false)} />
{/if}

<style>
  /* Each line says "Slide 3" already: no second number before it. The times of a long talk scroll, the button stays. */
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
  }

  .empty {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    gap: 12px;
    align-items: center;
    justify-content: center;
    background: var(--desk);
  }
  .alone {
    position: fixed;
    inset: 0;
    background: var(--screen);
  }
  .badge {
    padding: 2px 8px;
    border-radius: var(--radius);
    background: var(--accent-fill);
    color: var(--accent-ink);
  }
  .refused {
    color: var(--error);
  }
  .pace {
    color: var(--ink-soft);
  }
  .page {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 300px;
    max-height: 80vh;
    padding: 20px 24px;
  }
</style>

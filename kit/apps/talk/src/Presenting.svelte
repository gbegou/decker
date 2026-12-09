<!--
  The presenter's window of decker Talk, once a presentation is open: the presenter's
  view (from the shared front end), the keys of a speaker, and the commands.

  Each time the moment shown changes, or the audience is blacked, the host is told
  (`Talk.tell`), and the audience's window, which follows the same session, shows it.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { onMac } from "$ui/commands/shortcut";
  import Presenter from "$ui/parts/slides/Presenter.svelte";
  import type { OpenPresentation } from "$ui/slides/open.svelte";
  import { isPointerKey } from "$ui/slides/pointer";
  import { Talk } from "$ui/slides/talk.svelte";
  import { say } from "$ui/words/words";
  import { commandOfKey, commandsOf, type Window } from "./commands";
  import type { Windows } from "./windows";

  interface Props {
    backend: Backend;
    windows: Windows;
    presentation: OpenPresentation;
    /** Whether the audience's window opens by itself (in the app; a browser would block it). */
    audienceAtStart: boolean;
    /** Called when the speaker ends the talk. */
    onend: () => void;
  }
  let { backend, windows, presentation, audienceAtStart, onend }: Props = $props();

  // The window is made anew for another presentation (see App.svelte), so the
  // presentation of the first drawing is the presentation for good.
  // svelte-ignore state_referenced_locally
  const talk = new Talk(backend, presentation);
  /** The folder of the presentation: its path, without the file when the path names it. */
  // svelte-ignore state_referenced_locally
  const folder = presentation.path.replace(/[\\/]presentation\.toml$/, "");

  const view: Window = $state({
    notesSize: 18,
    openAudience: () => windows.openAudience(presentation.session, folder),
    end: () => {
      windows.closeAudience();
      onend();
    },
  });
  const commands = commandsOf(talk, view);

  // The host is told of every moment, for the audience's window.
  $effect(() => talk.tell());

  onMount(() => {
    // The talk starts when the window does: the timer runs from now.
    talk.toggleTimer(Date.now());
    if (audienceAtStart) view.openAudience();
  });
  onDestroy(() => windows.closeAudience());

  function keyDown(event: KeyboardEvent): void {
    if (event.ctrlKey || event.metaKey || event.altKey) {
      if (commands.press(event, onMac())) event.preventDefault();
      return;
    }
    const target = event.target as HTMLElement;
    if (target.matches("input, textarea, select")) return;
    if (isPointerKey(event.key)) {
      // Held: the audience sees the pointer until the key is let go.
      talk.holding = true;
      event.preventDefault();
      return;
    }
    const key = talk.read(event.key);
    if (key === null) return;
    event.preventDefault();
    const command = commandOfKey(key);
    if (command) commands.get(command).run();
  }

  $effect(() => {
    window.document.title = `${presentation.name} — ${say("talk.title")}`;
  });
</script>

<svelte:window onkeydown={keyDown} onkeyup={(event) => isPointerKey(event.key) && (talk.holding = false)} onblur={() => (talk.holding = false)} />

{#if presentation.model && talk.moments.length === 0}
  <div class="empty" role="alert">
    {say("talk.noSlides")}
    <button type="button" onclick={() => commands.get("talkEnd").run()}>{say("talkEnd")}</button>
  </div>
{:else}
  <Presenter
    {talk}
    {commands}
    notesSize={view.notesSize}
    items={["talkPrevious", "talkNext", "|", "talkBlack", "talkPointer", "|", "timerToggle", "timerReset", "|", "notesSmaller", "notesLarger", "|", "openAudience", "talkEnd"]}
  />
{/if}

<style>
  .empty {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    gap: 12px;
    align-items: center;
    justify-content: center;
  }
</style>

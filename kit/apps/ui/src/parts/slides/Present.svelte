<!--
  Presenting, simply: the slide on the whole window, click by click. A click, Space,
  Enter or an arrow goes on; Backspace or the arrow back goes back; Escape leaves.
  Only the slides of the talk are shown, or those of the edition seen in the editor, as decker Talk shows them (`Screen`): builds
  play, slides come in with their transitions. (decker Talk, with the presenter's window,
  notes and clock, is another app.)
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { findSlide } from "../../slides/model";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { momentsOf, presentKey, startAt, stepped } from "../../slides/present";
  import { say } from "../../words/words";
  import Screen from "./Screen.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** Called when the person leaves. */
    onleave: () => void;
  }
  let { presentation, onleave }: Props = $props();

  // The slides are those of when presenting started: editing is not possible meanwhile.
  // svelte-ignore state_referenced_locally
  const model = presentation.model;
  // svelte-ignore state_referenced_locally
  const moments = model ? momentsOf(model, presentation.presented) : [];
  // svelte-ignore state_referenced_locally
  let rank = $state(startAt(moments, presentation.slide));
  let screen: HTMLDivElement | undefined = $state();

  const moment = $derived(moments[rank] ?? null);

  onMount(() => screen?.focus());

  /** Whether the person is leaving: the keyboard then goes back to where it was. */
  let left = false;

  function leave(): void {
    left = true;
    onleave();
  }

  /** Keeps the keyboard here: Tab would take it to the window under the slides, and Escape be dead. */
  function keepKeyboard(event: FocusEvent): void {
    if (!left && !screen?.contains(event.target as Node)) screen?.focus();
  }

  /**
   * Every key is for the presentation: one that does nothing here must not do something to the slides,
   * unseen behind it.
   */
  function keyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const key = presentKey(event.key);
    if (!key) return;
    event.preventDefault();
    if (key === "leave") leave();
    else rank = stepped(rank, key, moments.length);
  }
</script>

<svelte:window onkeydowncapture={keyDown} onfocusincapture={keepKeyboard} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
<div
  class="present"
  bind:this={screen}
  role="dialog"
  aria-label={say("present.title")}
  tabindex="-1"
  data-present
  data-moment={moment ? `${moment.slide}:${moment.click}` : ""}
  onclick={() => (rank = stepped(rank, "next", moments.length))}
  oncontextmenu={(event) => {
    event.preventDefault();
    rank = stepped(rank, "previous", moments.length);
  }}
>
  <Screen
    present={(slide, click, width) => presentation.present(slide, click, width)}
    layers={(slide, width) => presentation.layers(slide, width)}
    {moment}
    slide={findSlide(model, moment?.slide ?? null)}
    size={presentation.size}
    transitions
    name="present"
  />
</div>

<style>
  .present {
    position: fixed;
    inset: 0;
    z-index: 50;
    outline: none;
    cursor: none;
  }
</style>

<!--
  Presenting, simply: the slide on the whole window, click by click. A click, Space,
  Enter or an arrow goes on; Backspace or the arrow back goes back; Escape leaves.
  Only the slides of the talk are shown.

  Each moment (a slide at a click) is asked of the session (`SlidesPresent`), which
  typesets the presentation one page a click. (decker Talk, with the presenter's
  window, notes and clock, is another app.)
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { momentsOf, presentKey, startAt, stepped } from "../../slides/present";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** Called when the person leaves. */
    onleave: () => void;
  }
  let { presentation, onleave }: Props = $props();

  // The moments are those of when presenting started: editing is not possible meanwhile.
  // svelte-ignore state_referenced_locally
  const moments = presentation.model ? momentsOf(presentation.model) : [];
  // svelte-ignore state_referenced_locally
  let rank = $state(startAt(moments, presentation.slide));
  /** The address of the picture shown, and of the one before (given back once replaced). */
  let shown: string | null = $state(null);
  let screen: HTMLDivElement | undefined = $state();

  const moment = $derived(moments[rank] ?? null);

  // The page of the moment is asked whenever the moment changes. An answer that comes
  // after the person went on is dropped.
  $effect(() => {
    const asked = moment;
    if (!asked) return;
    void presentation.present(asked.slide, asked.click).then((page) => {
      if (asked !== moment || !page) return;
      const address = URL.createObjectURL(new Blob([page.svg], { type: "image/svg+xml" }));
      if (shown) URL.revokeObjectURL(shown);
      shown = address;
    });
  });

  onMount(() => screen?.focus());
  onDestroy(() => {
    if (shown) URL.revokeObjectURL(shown);
  });

  function keyDown(event: KeyboardEvent): void {
    const key = presentKey(event.key);
    if (!key) return;
    event.preventDefault();
    event.stopPropagation();
    if (key === "leave") onleave();
    else rank = stepped(rank, key, moments.length);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="present"
  bind:this={screen}
  role="dialog"
  aria-label={say("present.title")}
  tabindex="-1"
  data-present
  data-moment={moment ? `${moment.slide}:${moment.click}` : ""}
  onkeydown={keyDown}
  onclick={() => (rank = stepped(rank, "next", moments.length))}
  oncontextmenu={(event) => {
    event.preventDefault();
    rank = stepped(rank, "previous", moments.length);
  }}
>
  {#if shown}
    <img src={shown} alt={moment ? say("present.where", { slide: rank + 1, click: moment.click }) : ""} draggable="false" />
  {/if}
</div>

<style>
  /* The screen of a projector: black around the slide, whatever the theme of the app. */
  .present {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--screen);
    outline: none;
    cursor: none;
  }
  img {
    max-width: 100%;
    max-height: 100%;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
</style>

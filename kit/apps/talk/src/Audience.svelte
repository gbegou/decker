<!--
  The audience's window of decker Talk: the moment the presenter shows, as large as
  fits, black around, nothing else. It follows the session the presenter's window
  opened (its number is in the address, `?audience=3`): see slides/follow.svelte.ts.
  Slides come in as their transitions say; videos play where the app can reach their
  files.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import Screen from "$ui/parts/slides/Screen.svelte";
  import { FollowedPresentation } from "$ui/slides/follow.svelte";
  import { findSlide } from "$ui/slides/model";
  import type { SessionId } from "$ui/wire/SessionId";
  import { say } from "$ui/words/words";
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

  let followed = $state<FollowedPresentation | null>(null);
  let lost = $state(false);

  /** The size of a slide when the presentation has not come yet. */
  const USUAL = { width: 960, height: 540 };

  onMount(async () => {
    try {
      followed = await FollowedPresentation.follow(backend, session);
    } catch {
      lost = true;
    }
  });
  onDestroy(() => followed?.leave());

  const moment = $derived(followed?.moment ?? null);
  const slide = $derived(findSlide(followed?.model ?? null, moment?.slide ?? null));
</script>

<svelte:head><title>{say("talk.title")}</title></svelte:head>

<div class="audience" data-audience>
  {#if followed && moment}
    <Screen
      name="audience"
      present={(slide, click) => followed?.present(slide, click) ?? Promise.resolve(null)}
      moment={{ slide: moment.slide, click: moment.click }}
      {slide}
      size={followed.model?.settings.size ?? USUAL}
      black={moment.black}
      pointer={moment.pointer ?? null}
      transitions
      videoAddress={(source) => windows.fileAddress(session, folder, source)}
    />
  {:else}
    <p class="waiting">{lost ? say("talk.lost") : say("talk.waiting")}</p>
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
    margin: 0;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-soft);
    cursor: default;
  }
</style>

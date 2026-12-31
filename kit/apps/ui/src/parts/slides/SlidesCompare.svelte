<!--
  What changed between two versions of a presentation, or since one: a list of the slides
  added, removed, changed and moved, each with its page before and after.

  The first version is the one the person pressed "Compare" on; the later one is chosen here,
  the present state at first.
-->
<script lang="ts">
  import { keepTab } from "../dialog";
  import { onDestroy } from "svelte";
  import { signed, type VersionCalls } from "../../document/versions";
  import { SlideImages } from "../../slides/pages";
  import type { ComparedSlide } from "../../wire/ComparedSlide";
  import type { SlideDifference } from "../../wire/SlideDifference";
  import type { SlidesCompared } from "../../wire/SlidesCompared";
  import type { Version } from "../../wire/Version";
  import type { VersionId } from "../../wire/VersionId";
  import { say, told } from "../../words/words";

  interface Props {
    /** What asks for the comparison. */
    calls: VersionCalls;
    /** The version compared. */
    version: Version;
    /** All the versions, the latest first. */
    versions: Version[];
    /** Closes the box. */
    onclose: () => void;
  }
  let { calls, version, versions, onclose }: Props = $props();

  const images = new SlideImages();
  onDestroy(() => images.clear());

  /** The versions saved after this one. */
  const later = $derived(versions.slice(0, Math.max(0, versions.findIndex((one) => one.id === version.id))));
  /** The one it is compared with; empty for the present state. */
  let chosen = $state<VersionId | "">("");
  let compared = $state.raw<SlidesCompared | null>(null);
  let refused = $state<string | null>(null);
  let box: HTMLDivElement | undefined = $state();
  $effect(() => box?.focus());

  $effect(() => {
    // An answer that comes after another version was chosen is not of what is asked now.
    let asked = true;
    compared = null;
    refused = null;
    calls.compareSlides(version.id, chosen === "" ? null : chosen).then(
      (found) => asked && (compared = found),
      (error: unknown) => asked && (refused = error instanceof Error ? error.message : String(error)),
    );
    return () => (asked = false);
  });

  /** What happened to a slide: one thing, or several. */
  function happened({ before, after, changed, notes, moved }: SlideDifference): string[] {
    if (!before) return [say("compare.added")];
    if (!after) return [say("compare.removed")];
    const all = [changed && say("compare.changed"), moved && say("compare.moved"), notes && say("compare.notes")];
    return all.filter((one) => one !== false);
  }

  /** The words of a version in the list. */
  const named = (one: Version) => [one.note, signed(one)].filter((part) => part !== "").join(" · ");

  /** Nothing typed here reaches the window's shortcuts; Escape closes. */
  function keyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    keepTab(event.currentTarget as HTMLElement, event);
    if (event.key === "Escape") onclose();
  }
</script>

{#snippet page(side: "before" | "after", slide: ComparedSlide | null, rank: number)}
  <div class="side" data-side={side}>
    {#if slide}
      <span class="page" style:aspect-ratio={slide.page ? `${slide.page.width} / ${slide.page.height}` : "16 / 9"}>
        {#if slide.page}<img src={images.of(`${side} ${rank}`, slide.page)} alt="" draggable="false" />{/if}
      </span>
      <span class="words">{say("compare.slide", { number: slide.rank + 1, title: slide.title })}</span>
    {/if}
  </div>
{/snippet}

<div class="veil" role="presentation" onclick={onclose}>
  <div
    class="dialog box"
    role="dialog"
    aria-modal="true"
    aria-label={say("compare.title")}
    tabindex="-1"
    data-slides-compare
    bind:this={box}
    onclick={(event) => event.stopPropagation()}
    onkeydown={keyDown}
  >
    <header>
      <h2>{say("compare.title")}</h2>
      <button type="button" onclick={onclose}>{say("news.close")}</button>
    </header>
    <div class="sides">
      <p>{say("compare.before")}: {named(version)}</p>
      <label>
        {say("compare.after")}
        <select bind:value={chosen}>
          <option value="">{say("compare.now")}</option>
          {#each later as one (one.id)}<option value={one.id}>{named(one)}</option>{/each}
        </select>
      </label>
    </div>
    <div class="list">
      {#if refused}
        <p class="refused" role="alert">{told(refused)}</p>
      {:else if !compared}
        <p class="soft" role="status">{say("compare.reading")}</p>
      {:else}
        {#if compared.changes.length === 0}<p class="soft">{say("compare.none")}</p>{/if}
        {#if compared.design}<p class="soft">{say("compare.design")}</p>{/if}
        <ul>
          {#each compared.changes as change, rank}
            <li>
              <p class="happened">{#each happened(change) as one (one)}<strong>{one}</strong>{/each}</p>
              <div class="sides">
                {@render page("before", change.before, rank)}
                {@render page("after", change.after, rank)}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
</div>

<style>
  .veil {
    align-items: center;
    padding-block: 24px;
  }
  .box {
    display: flex;
    flex-direction: column;
    width: min(820px, 94vw);
    max-height: 88vh;
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    flex: 1;
  }
  .sides {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .box > .sides {
    align-items: center;
    padding: 12px 16px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  select {
    flex: 1;
    min-width: 0;
  }
  .list {
    padding: 0 16px 16px;
    overflow-y: auto;
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .happened {
    display: flex;
    gap: 12px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .page {
    display: block;
    background: var(--paper);
    border-radius: 2px;
    box-shadow: var(--shadow-page);
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
  }
  .words {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-small);
  }
  p {
    margin: 0;
  }
  .soft {
    margin-block: 4px 12px;
    color: var(--ink-soft);
  }
  .refused {
    color: var(--error);
  }
</style>

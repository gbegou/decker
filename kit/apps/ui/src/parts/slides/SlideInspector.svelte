<!--
  The panel on the right of decker Stage: what can be changed of what is selected.
  One element: its panel (ElementPanel). Several: how many. None: the panel of the
  slide shown (SlidePanel), or of the layout or the theme being edited (DesignPanel).

  It reads the presentation the session last sent whole (`model`), which follows the
  edits a moment after them.
-->
<script lang="ts">
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { findDesign, findSlide, layoutNames } from "../../slides/model";
  import { clicksOf } from "../../slides/present";
  import { chosenElements } from "../../slides/selection";
  import { cellOf } from "../../slides/tables";
  import { say } from "../../words/words";
  import DesignPanel from "./DesignPanel.svelte";
  import ElementPanel from "./ElementPanel.svelte";
  import Layers from "./Layers.svelte";
  import SlidePanel from "./SlidePanel.svelte";
  import Timeline from "./Timeline.svelte";

  interface Props {
    presentation: OpenPresentation;
  }
  let { presentation }: Props = $props();

  const chosen = $derived(chosenElements(presentation.selection));
  const element = $derived(chosen.length === 1 ? presentation.element(chosen[0]!) : null);
  const slide = $derived(findSlide(presentation.model, presentation.slide));
  /** The layout or the theme being edited, if one is. */
  const design = $derived(findDesign(presentation.model, presentation.design));
</script>

<section class="inspector" aria-label={say("inspect.title")}>
  <h2>{say("inspect.title")}</h2>
  <div class="body">
    {#if element && (slide || design)}
      <!-- The key makes the fields new for another element, so that none shows the value of the last. -->
      {#key element.id}
        <ElementPanel
          {element} clicks={slide ? clicksOf(slide) : 0} run={(command) => presentation.run(command)}
          cell={cellOf(presentation.selection)}
          measure={(source) => presentation.pictureSize(source)}
        />
      {/key}
    {:else if chosen.length > 1}
      <p>{say("inspect.several", { count: chosen.length })}</p>
    {:else if design && presentation.design}
      {#key design.name}
        <DesignPanel container={presentation.design} {design} size={presentation.size} themes={presentation.model?.themes.map((theme) => theme.name) ?? []} run={(command) => presentation.run(command)} />
      {/key}
    {:else if slide}
      {#key slide.id}
        <SlidePanel {slide} layouts={layoutNames(presentation.model)} run={(command) => presentation.run(command)} />
      {/key}
    {:else}
      <p>{say("inspect.noSlide")}</p>
    {/if}
    {#if slide && !presentation.design && slide.elements.length > 0}
      <div class="layers"><Layers {presentation} slide={slide.id} elements={slide.elements} /></div>
    {/if}
    {#if slide && !presentation.design && clicksOf(slide) > 0}
      <div class="layers"><Timeline {presentation} {slide} /></div>
    {/if}
  </div>
</section>

<style>
  .inspector {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    padding: 10px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .body {
    flex: 1;
    overflow-y: auto;
    padding: 0 12px 16px;
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
  .layers {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
</style>

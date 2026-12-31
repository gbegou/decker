<!--
  The panel on the right of decker Stage: what can be changed of what is selected.
  One element: its panel (ElementPanel). Several: how many. None: the panel of the
  slide shown (SlidePanel), or of the layout or the theme being edited (DesignPanel).

  It reads the presentation the session last sent whole (`model`), which follows the
  edits a moment after them.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { provideUnsent } from "../../document/kept.svelte";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { tagsInUse } from "../../slides/editions";
  import { findDesign, findSlide, groupRect } from "../../slides/model";
  import { clicksOf } from "../../slides/present";
  import { chosenElements } from "../../slides/selection";
  import { paragraphOf } from "../../slides/fields";
  import { cellOf } from "../../slides/tables";
  import { say } from "../../words/words";
  import { hasPanel } from "../../document/atoms";
  import { FIELD_PATIENCE } from "../../document/order";
  import AtomPanel from "../inspect/AtomPanel.svelte";
  import DesignPanel from "./DesignPanel.svelte";
  import ElementPanel from "./ElementPanel.svelte";
  import Layers from "./Layers.svelte";
  import PresentationFields from "./PresentationFields.svelte";
  import SlidePanel from "./SlidePanel.svelte";
  import Timeline from "./Timeline.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** Called when the person is done with a formula or a citation: the keyboard goes back to the text. */
    onwent?: () => void;
  }
  let { presentation, onwent }: Props = $props();
  provideUnsent(() => presentation.unsent);

  /** The formula or the citation selected in the text being typed; its panel comes first. */
  const atom = $derived(presentation.text?.atom ?? null);
  let atomPanel: AtomPanel | undefined = $state();
  let elementPanel: ElementPanel | undefined = $state();
  /** Whether the keyboard is wanted in that panel as soon as it is there. */
  let wanted = false;
  /** Called when the keyboard that was wanted is there. */
  let taken: () => void = () => {};

  /**
   * Gives the keyboard to the field of a formula just put in (in a text or as a box), now or when it shows.
   * Resolves when it has it, or after a moment without a field.
   */
  export function focusSoon(): Promise<void> {
    wanted = true;
    const there = new Promise<void>((resolve) => {
      taken = resolve;
      setTimeout(resolve, FIELD_PATIENCE);
    });
    take();
    return there;
  }

  function take(): void {
    if (!wanted) return;
    if (atomPanel) atomPanel.focus();
    else if (!elementPanel?.focusFormula()) return;
    wanted = false;
    taken();
  }

  $effect(() => {
    if (atomPanel || elementPanel) take();
  });

  let section: HTMLElement | undefined = $state();

  /** Gives the keyboard to the field of the editions, once the panel of the slide is drawn. */
  export async function focusOnly(): Promise<void> {
    await tick();
    const field = section?.querySelector<HTMLInputElement>("[data-field=only]");
    field?.focus();
    field?.select();
  }

  const chosen = $derived(chosenElements(presentation.selection));
  const element = $derived(chosen.length === 1 ? presentation.element(chosen[0]!) : null);
  const slide = $derived(findSlide(presentation.model, presentation.slide));
  /** The layout or the theme being edited, if one is. */
  const design = $derived(findDesign(presentation.model, presentation.design));
</script>

<section bind:this={section} class="pane" aria-label={say("inspect.title")}>
  <h2 class="pane-title">{say("inspect.title")}</h2>
  <div class="pane-body">
    {#if atom && hasPanel(atom)}
      <div class="atom">
        <AtomPanel
          bind:this={atomPanel}
          {atom}
          onchange={(kind) => presentation.input({ type: "SetAtom", value: kind })}
          ondone={() => {
            // The caret goes after it, and one types on.
            presentation.input({ type: "Key", value: { key: "Right", extend: false, word: false } });
            onwent?.();
          }}
          names={(typed) => presentation.complete(typed, true)}
          latex={(source) => presentation.readLatex(source)}
          looks
          library={{ summaries: (keys) => presentation.summaries(keys), draw: (symbols) => presentation.drawSymbols(symbols) }}
        />
      </div>
    {/if}
    {#if element && (slide || design)}
      <!-- The key makes the fields new for another element, so that none shows the value of the last. -->
      {#key element.id}
        <ElementPanel
          bind:this={elementPanel}
          names={(typed) => presentation.complete(typed, true)}
          spoken={(source) => presentation.sayFormula(source)}
          latex={(source) => presentation.readLatex(source)}
          {onwent}
          onLayout={presentation.design !== null}
          group={groupRect(presentation.model, element.id)}
          {element} clicks={slide ? clicksOf(slide) : 0} run={(command) => presentation.run(command)}
          cell={cellOf(presentation.selection)}
          rank={paragraphOf(presentation.selection)}
          pictures={presentation.model?.meta.pictures ?? []}
          says={(file) => presentation.pictureSays(file)}
          onsend={(file, alt, replace) => presentation.sendPicture(file, alt, replace)}
          measure={(source) => presentation.pictureSize(source)}
          onundo={() => presentation.undo()}
          onredo={() => presentation.redo()}
        />
      {/key}
    {:else if chosen.length > 1}
      <p>{say("inspect.several", { count: chosen.length })}</p>
    {:else if design && presentation.design}
      {#key design.name}
        <DesignPanel container={presentation.design} {design} size={presentation.size} themes={presentation.model?.themes ?? []} run={(command) => presentation.run(command)} />
      {/key}
    {:else if slide}
      {#key slide.id}
        <SlidePanel {slide} {presentation} run={(command) => presentation.run(command)} />
      {/key}
      {#if presentation.model}
        <PresentationFields meta={presentation.model.meta} settings={presentation.model.settings} tags={tagsInUse(presentation.model)} run={(command) => presentation.run(command)} />
      {/if}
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
  p {
    color: var(--ink-soft);
  }
  .atom {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 16px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--line);
  }
  .atom :global(h2) {
    padding: 0;
  }
  .atom :global(label) {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .atom :global(label.check) {
    flex-direction: row;
    align-items: center;
  }
  .layers {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
</style>

<!--
  The panel beside a drawing being edited: the fields of the element selected (the
  panel of decker Stage, ElementPanel), or, when none is, the size of the drawing's area.
-->
<script lang="ts">
  import { keptFields, provideUnsent } from "$ui/document/kept.svelte";
  import { resized } from "$ui/document/drawing";
  import ElementPanel from "$ui/parts/slides/ElementPanel.svelte";
  import type { OpenPresentation } from "$ui/slides/open.svelte";
  import { provideColors } from "$ui/slides/colors";
  import { findSlide, groupRect } from "$ui/slides/model";
  import { chosenElements } from "$ui/slides/selection";
  import { cellOf } from "$ui/slides/tables";
  import { say } from "$ui/words/words";

  interface Props {
    drawing: OpenPresentation;
  }
  let { drawing }: Props = $props();
  provideUnsent(() => drawing.unsent);
  const kept = keptFields();

  // A new shape has the accent color: without the colors of the drawing its field would show black.
  provideColors(() => drawing.colors);

  const chosen = $derived(chosenElements(drawing.selection));
  const element = $derived(chosen.length === 1 ? drawing.element(chosen[0]!) : null);
  const slide = $derived(findSlide(drawing.model, drawing.slide));

  /** Gives the area a new size, from what the two fields hold. */
  function resize(width: number, height: number): void {
    const settings = drawing.model?.settings;
    if (!settings) return;
    const command = resized(settings, width, height);
    if (command) drawing.run(command);
  }
</script>

<section class="pane" aria-label={say("inspect.title")}>
  <h2 class="pane-title">{say("inspect.title")}</h2>
  <div class="pane-body">
    {#if element && slide}
      {#key element.id}
        <ElementPanel
          {element}
          group={groupRect(drawing.model, element.id)}
          clicks={null}
          run={(command) => drawing.run(command)}
          spoken={(source) => drawing.sayFormula(source)}
          cell={cellOf(drawing.selection)}
          pictures={drawing.model?.meta.pictures ?? []}
          says={(file) => drawing.pictureSays(file)}
          onsend={(file, alt, replace) => drawing.sendPicture(file, alt, replace)}
          measure={(source) => drawing.pictureSize(source)}
          onundo={() => drawing.undo()}
          onredo={() => drawing.redo()}
        />
      {/key}
    {:else if chosen.length > 1}
      <p>{say("inspect.several", { count: chosen.length })}</p>
    {:else}
      <h3>{say("drawing.size")}</h3>
      <label>
        <span>{say("drawing.width")}</span>
        <input
          type="number"
          min="24"
          step="10"
          data-field="drawing-width"
          {@attach kept(() => drawing.size.width, (typed) => resize(Number.parseFloat(typed), drawing.size.height))}
        />
      </label>
      <label>
        <span>{say("drawing.height")}</span>
        <input
          type="number"
          min="24"
          step="10"
          data-field="drawing-height"
          {@attach kept(() => drawing.size.height, (typed) => resize(drawing.size.width, Number.parseFloat(typed)))}
        />
      </label>
      <p>{say("drawing.how")}</p>
    {/if}
  </div>
</section>

<style>
  h3 {
    margin: 0 0 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 10px;
  }
  label span {
    color: var(--ink-soft);
  }
  p {
    color: var(--ink-soft);
  }
</style>

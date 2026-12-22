<!--
  The panel beside a drawing being edited: the fields of the element selected (the
  panel of decker Stage, ElementPanel), or, when none is, the size of the drawing's area.
-->
<script lang="ts">
  import { resized } from "$ui/document/drawing";
  import ElementPanel from "$ui/parts/slides/ElementPanel.svelte";
  import type { OpenPresentation } from "$ui/slides/open.svelte";
  import { clicksOf } from "$ui/slides/present";
  import { findSlide } from "$ui/slides/model";
  import { chosenElements } from "$ui/slides/selection";
  import { cellOf } from "$ui/slides/tables";
  import { say } from "$ui/words/words";

  interface Props {
    drawing: OpenPresentation;
  }
  let { drawing }: Props = $props();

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

<section class="panel" aria-label={say("inspect.title")}>
  <h2>{say("inspect.title")}</h2>
  <div class="body">
    {#if element && slide}
      {#key element.id}
        <ElementPanel
          {element}
          clicks={clicksOf(slide)}
          run={(command) => drawing.run(command)}
          cell={cellOf(drawing.selection)}
          measure={(source) => drawing.pictureSize(source)}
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
          value={drawing.size.width}
          onchange={(event) => resize(event.currentTarget.valueAsNumber, drawing.size.height)}
        />
      </label>
      <label>
        <span>{say("drawing.height")}</span>
        <input
          type="number"
          min="24"
          step="10"
          data-field="drawing-height"
          value={drawing.size.height}
          onchange={(event) => resize(drawing.size.width, event.currentTarget.valueAsNumber)}
        />
      </label>
      <p>{say("drawing.how")}</p>
    {/if}
  </div>
</section>

<style>
  .panel {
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
  h3 {
    margin: 0 0 8px;
    font-size: 12px;
    font-weight: 600;
  }
  .body {
    flex: 1;
    overflow-y: auto;
    padding: 0 12px 16px;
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
  input {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 4px 6px;
    background: var(--paper);
    color: var(--ink);
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
</style>

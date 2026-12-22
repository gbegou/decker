<!--
  The elements of the slide shown, from front to back, as PowerPoint's selection pane
  lists them: a click selects one; ↑ and ↓ move it in the order; the boxes lock it (it
  stays where it is on the canvas) or hide it (it is left out of the slide). Each button
  selects the element first, then runs the command on it: one step of undo each.
-->
<script lang="ts">
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { labelOf } from "../../slides/arrange";
  import { chosenElements } from "../../slides/selection";
  import type { Element } from "../../wire/Element";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { SlideId } from "../../wire/SlideId";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** The slide shown. */
    slide: SlideId;
    /** Its elements, back to front, as the presentation has them. */
    elements: Element[];
  }
  let { presentation, slide, elements }: Props = $props();

  const chosen = $derived(chosenElements(presentation.selection));
  /** Front first, as a list of layers reads. */
  const fronts = $derived([...elements].reverse());

  /** Selects one element. */
  function choose(element: Element): void {
    presentation.select({ type: "Elements", value: { container: { type: "Slide", value: slide }, elements: [element.id] } });
  }

  /** Selects one element and runs a command on it. */
  function runOn(element: Element, command: SlideCommand): void {
    choose(element);
    presentation.run(command);
  }
</script>

<fieldset data-layers>
  <legend>{say("layers.title")}</legend>
  <p>{say("layers.hint")}</p>
  {#each fronts as element (element.id)}
    {@const name = labelOf(element)}
    <div class="row" class:chosen={chosen.includes(element.id)} class:hidden={element.attrs.hidden} data-layer={element.id}>
      <button type="button" class="name" onclick={() => choose(element)}>{name}</button>
      <button type="button" title={say("layers.forward", { name })} aria-label={say("layers.forward", { name })} onclick={() => runOn(element, { type: "Reorder", value: "Forward" })}>↑</button>
      <button type="button" title={say("layers.backward", { name })} aria-label={say("layers.backward", { name })} onclick={() => runOn(element, { type: "Reorder", value: "Backward" })}>↓</button>
      <label title={say("layers.locked", { name })}>
        <input type="checkbox" data-lock checked={element.attrs.locked} aria-label={say("layers.locked", { name })} onchange={(event) => runOn(element, { type: "SetLocked", value: event.currentTarget.checked })} />🔒
      </label>
      <label title={say("layers.hidden", { name })}>
        <input type="checkbox" data-hide checked={element.attrs.hidden} aria-label={say("layers.hidden", { name })} onchange={(event) => runOn(element, { type: "SetHidden", value: event.currentTarget.checked })} />⦸
      </label>
    </div>
  {/each}
</fieldset>

<style>
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  legend {
    padding: 0;
    margin-bottom: 4px;
    font-weight: 600;
  }
  p {
    margin: 0 0 4px;
    color: var(--ink-soft);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 2px;
    border-radius: var(--radius);
  }
  .row.chosen {
    background: var(--accent-soft);
  }
  .row.hidden .name {
    color: var(--ink-soft);
    text-decoration: line-through;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    border: 0;
    background: none;
    padding: 3px 4px;
    cursor: pointer;
  }
  button:not(.name) {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 0 5px;
    cursor: pointer;
  }
  label {
    display: flex;
    align-items: center;
    font-size: 11px;
  }
</style>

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
  import Icon from "../../icons/Icon.svelte";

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
    <!-- As much of it as the panel is wide, and more in the tooltip. -->
    {@const long = labelOf(element, 100)}
    <div class="row" class:chosen={chosen.includes(element.id)} class:hidden={element.attrs.hidden} data-layer={element.id}>
      <button type="button" class="name" data-tip={long} onclick={() => choose(element)}>{long}</button>
      <button type="button" class="quiet icon" data-tip={say("layers.forward", { name })} aria-label={say("layers.forward", { name })} onclick={() => runOn(element, { type: "Reorder", value: "Forward" })}><Icon name="up" size={14} /></button>
      <button type="button" class="quiet icon" data-tip={say("layers.backward", { name })} aria-label={say("layers.backward", { name })} onclick={() => runOn(element, { type: "Reorder", value: "Backward" })}><Icon name="down" size={14} /></button>
      <label class:on={element.attrs.locked} data-tip={say("layers.locked", { name })}>
        <input type="checkbox" data-lock checked={element.attrs.locked} aria-label={say("layers.locked", { name })} onchange={(event) => runOn(element, { type: "SetLocked", value: event.currentTarget.checked })} /><Icon name={element.attrs.locked ? "lock" : "unlock"} size={14} />
      </label>
      <label class:on={element.attrs.hidden} data-tip={say("layers.hidden", { name })}>
        <input type="checkbox" data-hide checked={element.attrs.hidden} aria-label={say("layers.hidden", { name })} onchange={(event) => runOn(element, { type: "SetHidden", value: event.currentTarget.checked })} /><Icon name={element.attrs.hidden ? "hidden" : "eye"} size={14} />
      </label>
    </div>
  {/each}
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  p {
    margin: 0 0 4px;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .row {
    display: flex;
    align-items: center;
    min-height: 26px;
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
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    border: 0;
    background: none;
    padding: 3px 6px;
  }
  .row:hover {
    background: var(--hover);
  }
  /* The lock and the eye are boxes to tick, drawn as icons: the box itself is there, unseen,
     for the keyboard and for screen readers. */
  label {
    position: relative;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius);
    color: var(--ink-soft);
    opacity: 0.8;
  }
  label:hover {
    background: var(--hover);
    opacity: 1;
  }
  label.on {
    color: var(--accent);
    opacity: 1;
  }
  label:focus-within {
    outline: 2px solid var(--accent);
    opacity: 1;
  }
  label input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
  }
  /* Until the row is pointed at or chosen, the name has their room; the keyboard finds them all the same. */
  .row > button.icon {
    width: 0;
    min-width: 0;
    padding: 0;
    border: 0;
    overflow: hidden;
    opacity: 0;
  }
  .row:hover > button.icon,
  .row:focus-within > button.icon,
  .row.chosen > button.icon {
    width: 24px;
    margin-left: 2px;
    opacity: 1;
  }
</style>

<!--
  The look of a formula on a slide, under its field: whether it is displayed, and the color of the part selected.
  Both are written in the formula itself (`slides/formulaLooks.ts`).
-->
<script lang="ts">
  import { colorOf, hexOf } from "../../document/fields";
  import { providedColors, ROLES, shownColor } from "../../slides/colors";
  import { colorAround, colored, displayed, isDisplayed, notDisplayed, uncolored, type Stretch } from "../../slides/formulaLooks";
  import type { Paint } from "../../wire/Paint";
  import type { Role } from "../../wire/Role";
  import { say } from "../../words/words";
  import ColorField from "../ColorField.svelte";

  interface Props {
    source: string;
    /** What is selected in the field. */
    selected: Stretch;
    /** Whether it stands in a line of text, where it can be displayed or not. */
    displays: boolean;
    onchange: (source: string) => void;
  }
  let { source, selected, displays, onchange }: Props = $props();

  const provided = providedColors();
  const colors = $derived(provided());
  const around = $derived(colorAround(source, selected));

  /** The color of the part selected; that of the text where it has none, or one that was typed in another way. */
  const paint: Paint = $derived.by(() => {
    const role = ROLES.find((role) => around?.color === `#theme.${role}`);
    const hex = /^#rgb\("#?([0-9a-f]{6})"\)$/i.exec(around?.color ?? "")?.[1];
    return role ?? colorOf(`#${hex}`) ?? "text";
  });

  function paintIt(chosen: Paint): void {
    const role = ROLES.includes(chosen as Role);
    onchange(colored(source, selected, role ? `#theme.${chosen as Role}` : `#rgb("${hexOf(shownColor(chosen, colors))}")`));
  }
</script>

{#if displays}
  <label class="check" data-tip={say("formula.displayedHint")}>
    <input
      type="checkbox"
      data-formula-displayed
      checked={isDisplayed(source)}
      onchange={(event) => onchange(event.currentTarget.checked ? displayed(source) : notDisplayed(source))}
    />
    {say("formula.displayed")}
  </label>
{/if}
<div class="color" data-formula-color>
  <span>{say("formula.color")}</span>
  <ColorField value={paint} label={say("formula.color")} onchange={paintIt} />
  {#if around}
    <button type="button" onclick={() => onchange(uncolored(source, selected))}>{say("formula.noColor")}</button>
  {/if}
  <small>{say("formula.colorHint")}</small>
</div>

<style>
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .color {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }
  span,
  small {
    font-size: var(--text-small);
  }
  small {
    color: var(--ink-soft);
  }
</style>

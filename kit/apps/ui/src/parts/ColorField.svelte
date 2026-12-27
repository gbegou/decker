<!--
  A color to choose: the colors of the theme first, as small squares (what takes one of
  them follows the theme), then any other color. Where there is no theme, as in decker
  Write, only the last.
-->
<script lang="ts">
  import { colorOf, hexOf, type Rgb } from "../document/fields";
  import { clearnessOf, isBlend, isClear, isTone, partsOf, providedColors, rolesOffered, seenAt, shownColor, type FullColor, type Tone } from "../slides/colors";
  import type { Paint } from "../wire/Paint";
  import type { Role } from "../wire/Role";
  import { say } from "../words/words";
  import Transparency from "./inspect/Transparency.svelte";

  interface Props {
    value: Paint;
    /** What the color is of, for a screen reader. */
    label: string;
    /** Called when one is chosen. */
    onchange: (chosen: Paint) => void;
    /** It is a color the theme itself gives: it cannot be another of the theme's. */
    own?: boolean;
    /** It can be seen through: how much is asked. A color that is already so has it anyway. */
    clears?: boolean;
    /** Each key pressed in the field of other colors. */
    onkeydown?: (event: KeyboardEvent) => void;
    /** The field of other colors, to give it the keyboard. */
    field?: HTMLInputElement;
  }
  let { value, label, onchange, own = false, clears = false, onkeydown, field = $bindable() }: Props = $props();

  const provided = providedColors();
  const colors = $derived(own ? null : provided());
  const shown = $derived(shownColor(value, colors));
  /** The color when all of it is seen, and how much is: another color is seen as much. */
  const full = $derived(isBlend(value) ? { color: value, seen: 100 } : clearnessOf(value));
  const choose = (color: FullColor) => onchange(seenAt(color, full.seen));

  /** What a color of the theme is called. */
  function nameOf(paint: Role | Tone): string {
    if (!isTone(paint)) return say(`color.${paint}`);
    const { role, light } = partsOf(paint);
    return say(light > 0 ? "color.lighter" : "color.darker", { color: say(`color.${role}`), percent: Math.abs(light) });
  }
  const css = (color: Rgb) => hexOf(color);
</script>

<span class="colors" role="group" aria-label={label}>
  {#if colors}
    {#each rolesOffered(colors, full.color) as role (role)}
      <button
        type="button"
        class="swatch"
        data-role={role}
        aria-label={nameOf(role)}
        data-tip={nameOf(role)}
        aria-pressed={full.color === role}
        style:background={css(shownColor(role, colors))}
        onclick={() => choose(role)}
      ></button>
    {/each}
  {/if}
  <input
    type="color"
    bind:this={field}
    aria-label={colors ? say("color.other") : label}
    data-tip={colors ? say("color.other") : undefined}
    class:unused={colors !== null && typeof full.color === "string" && !isBlend(full.color)}
    value={hexOf(shown)}
    onchange={(event) => {
      const chosen = colorOf(event.currentTarget.value);
      if (chosen) choose(chosen);
    }}
    {onkeydown}
  />
  {#if !isBlend(value) && (clears || isClear(value))}
    <Transparency seen={full.seen} onchange={(seen) => onchange(seenAt(clearnessOf(value).color, seen))} />
  {/if}
</span>

<style>
  .colors {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .swatch {
    width: 20px;
    min-width: 20px;
    height: 20px;
    min-height: 20px;
    padding: 0;
    border: 1px solid var(--line-strong, var(--line));
    border-radius: 4px;
  }
  .swatch[aria-pressed="true"] {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  input[type="color"] {
    width: 36px;
  }
  /* The color is one of the theme's: the field of other colors stands back, but its edge is seen. */
  input.unused::-webkit-color-swatch {
    opacity: 0.4;
  }
  input.unused::-moz-color-swatch {
    opacity: 0.4;
  }
</style>

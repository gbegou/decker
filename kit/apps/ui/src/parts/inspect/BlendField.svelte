<!--
  What something is filled with: one color, or a gradient from it to others. Ticking the gradient
  keeps the color as its first; unticking it leaves that one.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { decimalOf } from "../../document/fields";
  import { blendOf, isBlend, MOST_STOPS, partsOfBlend, providedColors, WHITE, withStop, type OneColor, type Stop, type Way } from "../../slides/colors";
  import type { Paint } from "../../wire/Paint";
  import type { Words } from "../../words/en";
  import { say } from "../../words/words";
  import ColorField from "../ColorField.svelte";

  interface Props {
    value: Paint;
    /** What it is the color of. */
    label: string;
    onchange: (chosen: Paint) => void;
    /** The colors are ones the theme itself gives. */
    own?: boolean;
    /** The colors can be seen through. */
    clears?: boolean;
  }
  let { value, label, onchange, own = false, clears = false }: Props = $props();
  const kept = keptFields();

  const provided = providedColors();
  /** The gradient, if it is one. */
  const blend = $derived(isBlend(value) ? partsOfBlend(value) : null);
  const first = $derived(blend ? blend.stops[0]!.color : (value as OneColor));

  /** Changes one color of the gradient, or its place. */
  function changeStop(rank: number, change: Partial<Stop>): void {
    if (blend) onchange(blendOf(blend.stops.with(rank, { ...blend.stops[rank]!, ...change }), blend.way));
  }
  const go = (way: Way) => blend && onchange(blendOf(blend.stops, way));
</script>

{#snippet number(field: string, words: keyof Words, shown: number, range: { min?: number; max?: number }, changed: (typed: number) => void)}
  <input
    type="number"
    step="any"
    data-field={field}
    aria-label={say(words)}
    data-tip={say(words)}
    {@attach kept(() => shown, (text) => {
      const typed = decimalOf(text, range);
      if (typeof typed !== "number") return false;
      changed(Math.round(typed));
    })}
  />
{/snippet}

<ColorField
  value={first}
  {label}
  {own}
  {clears}
  onchange={(chosen) => (blend ? changeStop(0, { color: chosen as OneColor }) : onchange(chosen))}
/>
<div class="gradient">
  <!-- A gradient starts down to white, which shows on any color but white. -->
  <label>
    <input
      type="checkbox"
      data-field="gradient"
      checked={blend !== null}
      onchange={(event) =>
        onchange(
          event.currentTarget.checked
            ? blendOf([{ color: first, at: 0 }, { color: WHITE, at: 100 }], { angle: 90 })
            : first,
        )}
    />
    <span>{say("fields.gradient")}</span>
  </label>
  {#if blend}
    <select
      data-field="way"
      aria-label={say("fields.way")}
      value={"angle" in blend.way ? "line" : "circle"}
      onchange={(event) => go(event.currentTarget.value === "line" ? { angle: 90 } : { x: 50, y: 50 })}
    >
      <option value="line">{say("fields.wayLine")}</option>
      <option value="circle">{say("fields.wayCircle")}</option>
    </select>
    {#if "angle" in blend.way}
      {@render number("angle", "fields.angle", blend.way.angle, {}, (angle) => go({ angle }))}
    {:else}
      {@const { x, y } = blend.way}
      {@render number("centerX", "fields.centerX", x, { min: -200, max: 300 }, (x) => go({ x, y }))}
      {@render number("centerY", "fields.centerY", y, { min: -200, max: 300 }, (y) => go({ x, y }))}
    {/if}
    {#each blend.stops as stop, rank}
      {#if rank > 0}
        {@const words = say("fields.colorOf", { rank: rank + 1 })}
        <div class="stop" data-stop={rank}>
          <ColorField value={stop.color} label={words} {own} {clears} onchange={(chosen) => changeStop(rank, { color: chosen as OneColor })} />
          {@render number("at", "fields.place", stop.at, { min: 0, max: 100 }, (at) => changeStop(rank, { at }))}
          {#if blend.stops.length > 2}
            <button type="button" aria-label={say("fields.dropColor", { rank: rank + 1 })} onclick={() => onchange(blendOf(blend.stops.toSpliced(rank, 1), blend.way))}>✕</button>
          {/if}
        </div>
      {/if}
    {/each}
    <button
      type="button"
      data-add-stop
      disabled={blend.stops.length >= MOST_STOPS}
      onclick={() => onchange(blendOf(withStop(blend.stops, own ? null : provided()), blend.way))}
    >
      {say("fields.addColor")}
    </button>
  {/if}
</div>

<style>
  .gradient,
  .stop {
    display: flex;
    flex-basis: 100%;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
  }
  label {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 8px;
  }
  input[type="number"] {
    width: 56px;
  }
</style>

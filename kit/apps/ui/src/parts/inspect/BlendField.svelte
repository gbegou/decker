<!--
  What something is filled with: one color, or a gradient from it to a second one. Ticking the gradient
  keeps the color as its first; unticking it leaves that one.
-->
<script lang="ts">
  import { decimalOf } from "../../document/fields";
  import { blendOf, endsOf, isBlend, WHITE, type OneColor } from "../../slides/colors";
  import type { Paint } from "../../wire/Paint";
  import { say } from "../../words/words";
  import ColorField from "../ColorField.svelte";

  interface Props {
    value: Paint;
    /** What it is the color of. */
    label: string;
    onchange: (chosen: Paint) => void;
    /** The colors are ones the theme itself gives. */
    own?: boolean;
  }
  let { value, label, onchange, own = false }: Props = $props();

  /** The colors of the gradient, or the one color as its first. */
  const ends = $derived(isBlend(value) ? endsOf(value) : null);
  const first = $derived(ends ? ends.from : (value as OneColor));
</script>

<ColorField
  value={first}
  {label}
  {own}
  onchange={(chosen) => onchange(ends ? blendOf(chosen as OneColor, ends.to, ends.angle) : chosen)}
/>
<div class="gradient">
  <!-- A gradient starts down to white, which shows on any color but white. -->
  <label>
    <input
      type="checkbox"
      data-field="gradient"
      checked={ends !== null}
      onchange={(event) => onchange(event.currentTarget.checked ? blendOf(first, WHITE, 90) : first)}
    />
    <span>{say("fields.gradient")}</span>
  </label>
  {#if ends}
    <ColorField
      value={ends.to}
      label={say("fields.secondColor")}
      {own}
      onchange={(chosen) => onchange(blendOf(ends.from, chosen as OneColor, ends.angle))}
    />
    <input
      type="number"
      step="any"
      data-field="angle"
      aria-label={say("fields.angle")}
      data-tip={say("fields.angle")}
      value={ends.angle}
      onchange={(event) => {
        const angle = decimalOf(event.currentTarget.value, {});
        if (typeof angle === "number") onchange(blendOf(ends.from, ends.to, angle));
      }}
    />
  {/if}
</div>

<style>
  .gradient {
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

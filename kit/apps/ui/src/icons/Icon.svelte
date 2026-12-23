<!--
  One icon, by its name in `icons.ts`, in the colour of the text around it.

  It says nothing to a screen reader: the button that holds it has the words, in its
  `aria-label` or beside the icon.
-->
<script lang="ts">
  import { ICONS, type IconName } from "./icons";

  interface Props {
    name: IconName;
    /** Its side, in pixels. */
    size?: number;
  }
  let { name, size = 16 }: Props = $props();

  const drawing = $derived(ICONS[name]);
</script>

<svg class="drawn" width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" data-icon={name}>
  {#if drawing.filled}<path d={drawing.filled} fill="currentColor" />{/if}
  {#if drawing.lines}
    <path
      d={drawing.lines}
      fill="none"
      stroke="currentColor"
      stroke-width={drawing.width ?? 1.35}
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  {/if}
</svg>

<style>
  .drawn {
    flex: none;
    display: block;
  }
</style>

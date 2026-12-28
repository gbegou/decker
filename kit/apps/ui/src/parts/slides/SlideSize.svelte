<!--
  The size of the slides: one of those with a name, or a width and a height typed. These two are sent
  together, by the button that shows once one differs or by Enter: what is on the slides is scaled to
  the new size, and would be scaled to a width without its height.
-->
<script lang="ts">
  import { SIZE_NAMES, SLIDE_SIZES, sizeName, type SlideSizeName } from "../../slides/sizes";
  import type { Size } from "../../wire/Size";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { say } from "../../words/words";

  interface Props {
    size: Size;
    /** Runs a command on the presentation. */
    run: (command: SlideCommand) => void;
  }
  let { size, run }: Props = $props();

  const name = $derived(sizeName(size));
  /** What is typed in the fields; the size there is until something is. */
  let width = $derived(rounded(size.width));
  let height = $derived(rounded(size.height));
  const typed = $derived(width !== rounded(size.width) || height !== rounded(size.height));

  /** A length as its field shows it. */
  function rounded(length: number): string {
    return String(Math.round(length * 10) / 10);
  }

  function resize(value: Size): void {
    run({ type: "ResizeSlides", value });
  }
</script>

<form
  data-slide-size={name ?? "custom"}
  onsubmit={(event) => {
    event.preventDefault();
    if (typed) resize({ width: Number(width), height: Number(height) });
  }}
>
  <label class="wide" data-tip={say("slideSize.hint")}>
    <span>{say("slideSize.title")}</span>
    <select value={name ?? ""} onchange={(event) => resize(SLIDE_SIZES[event.currentTarget.value as SlideSizeName])}>
      {#each SIZE_NAMES as one (one)}<option value={one}>{say(`slideSize.${one}`)}</option>{/each}
      <!-- Not one to choose: the width and the height make it. -->
      {#if name === null}<option value="" disabled>{say("slideSize.custom")}</option>{/if}
    </select>
  </label>
  <label>
    <span>{say("inspect.width")}</span>
    <input inputmode="decimal" autocomplete="off" bind:value={width} />
  </label>
  <label>
    <span>{say("inspect.height")}</span>
    <input inputmode="decimal" autocomplete="off" bind:value={height} />
  </label>
  {#if typed}<button class="wide" data-resize-slides>{say("slideSize.resize")}</button>{/if}
</form>

<style>
  form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .wide {
    grid-column: 1 / -1;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>

<!--
  The size of the slides: one of those with a name, or a width and a height typed. These two are sent
  together, by the button that shows once one differs or by Enter: what is on the slides is scaled to
  the new size, and would be scaled to a width without its height.
-->
<script lang="ts">
  import { untrack } from "svelte";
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
  // Words and not the size itself, which comes again with every answer of the session.
  const wide = $derived(rounded(size.width));
  const high = $derived(rounded(size.height));
  /** What is typed in the fields; `null` where nothing is. */
  let typedWidth = $state<string | null>(null);
  let typedHeight = $state<string | null>(null);
  const width = $derived(typedWidth ?? wide);
  const height = $derived(typedHeight ?? high);
  const typed = $derived(width !== wide || height !== high);
  /** The size asked for last, until the slides have it. */
  let asked: Size | null = null;

  // Another size came. The one asked for leaves alone what was typed since; after any other (an undo), the
  // fields show it.
  $effect(() => {
    const now = [wide, high];
    untrack(() => {
      const own = asked === null ? null : [rounded(asked.width), rounded(asked.height)];
      if (own !== null && own.join() !== now.join()) return;
      asked = null;
      if (own === null || same(typedWidth, wide)) typedWidth = null;
      if (own === null || same(typedHeight, high)) typedHeight = null;
    });
  });

  /** Whether what is typed is this length. */
  function same(text: string | null, length: string): boolean {
    return text !== null && rounded(Number(text)) === length;
  }

  /** A length as its field shows it. */
  function rounded(length: number): string {
    return String(Math.round(length * 10) / 10);
  }

  function resize(value: Size): void {
    asked = value;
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
    <select value={name ?? ""} onchange={(event) => {
      typedWidth = typedHeight = null;
      resize(SLIDE_SIZES[event.currentTarget.value as SlideSizeName]);
    }}>
      {#each SIZE_NAMES as one (one)}<option value={one}>{say(`slideSize.${one}`)}</option>{/each}
      <!-- Not one to choose: the width and the height make it. -->
      {#if name === null}<option value="" disabled>{say("slideSize.custom")}</option>{/if}
    </select>
  </label>
  <label>
    <span>{say("inspect.width")}</span>
    <input inputmode="decimal" autocomplete="off" bind:value={() => width, (now) => (typedWidth = now)} />
  </label>
  <label>
    <span>{say("inspect.height")}</span>
    <input inputmode="decimal" autocomplete="off" bind:value={() => height, (now) => (typedHeight = now)} />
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

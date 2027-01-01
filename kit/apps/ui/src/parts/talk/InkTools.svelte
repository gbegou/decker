<!--
  The small toolbar of the pointer and the ink, over the slide of the presenter's view: the
  laser, the pen, the highlighter, the eraser, then the colors and widths of the tool in
  hand, taking back the last stroke and clearing the slide. Its buttons are commands of the
  app (with their keys: L, P, H, E, Ctrl+Z, C).

  It fades away when the mouse has not moved over the slide for a while, so that it does not
  hide the slide the presenter talks about, and comes back as soon as it moves.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { Registry } from "../../commands/registry";
  import type { Talk } from "../../slides/talk.svelte";
  import { HIGHLIGHTER_COLORS, PEN_COLORS, PEN_WIDTHS } from "../../talk/ink";
  import { say } from "../../words/words";
  import Toolbar from "../Toolbar.svelte";

  interface Props {
    talk: Talk;
    commands: Registry;
    /** Whether the mouse moved over the slide lately: the toolbar shows. */
    awake: boolean;
  }
  let { talk, commands, awake }: Props = $props();

  /** Whether the mouse is on the toolbar itself: it stays while it is. */
  let hovered = $state(false);
  const colors = $derived(talk.tool === "highlighter" ? HIGHLIGHTER_COLORS : PEN_COLORS);
  const shown = $derived(awake || hovered || talk.tool !== "none");
  onDestroy(() => (hovered = false));
</script>

<div
  class="tools"
  class:shown
  data-ink-tools
  role="toolbar"
  tabindex="-1"
  aria-label={say("talk.tools")}
  onpointerenter={() => (hovered = true)}
  onpointerleave={() => (hovered = false)}
>
  <Toolbar {commands} items={["toolLaser", "toolPen", "toolHighlighter", "toolEraser", "|", "inkUndo", "inkClear"]} />
  {#if talk.tool === "pen" || talk.tool === "highlighter"}
    <span class="gap"></span>
    {#each colors as color}
      {@const current = talk.tool === "pen" ? talk.penColor === color : talk.highlighterColor === color}
      <button
        type="button"
        class="swatch"
        class:current
        style:background={color}
        data-tip={say("talk.color")}
        aria-label={say("talk.color")}
        aria-pressed={current}
        data-color={color}
        onmousedown={(event) => event.preventDefault()}
        onclick={() => (talk.tool === "pen" ? (talk.penColor = color) : (talk.highlighterColor = color))}
      ></button>
    {/each}
    {#if talk.tool === "pen"}
      <span class="gap"></span>
      {#each PEN_WIDTHS as width, rank}
        <button
          type="button"
          class="width"
          class:current={talk.penWidth === width}
          data-tip={say("talk.width")}
          aria-label={say("talk.width")}
          aria-pressed={talk.penWidth === width}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => (talk.penWidth = width)}
        >
          <span style:height="{2 + rank * 3}px"></span>
        </button>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .tools {
    position: absolute;
    left: 50%;
    bottom: 6px;
    /* As wide as it needs (half of the slide's width is not enough with the pen), and on two lines in a small window. */
    width: max-content;
    max-width: 100%;
    box-sizing: border-box;
    transform: translateX(-50%);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius-large);
    background: var(--surface);
    box-shadow: var(--shadow-menu);
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.4s;
  }
  .tools > :global(*) {
    flex: none;
  }
  .tools.shown {
    opacity: 1;
    pointer-events: auto;
  }
  .gap {
    width: 1px;
    height: 18px;
    margin: 0 4px;
    background: var(--line);
  }
  .swatch {
    width: 22px;
    height: 22px;
    min-height: 0;
    padding: 0;
    border: 2px solid var(--surface);
    border-radius: 50%;
    box-shadow: 0 0 0 1px var(--line-strong);
  }
  .width {
    width: 28px;
    padding: 0 4px;
    border-color: transparent;
    background-color: transparent;
  }
  .width span {
    display: block;
    width: 100%;
    border-radius: 3px;
    background: var(--ink);
  }
  .swatch.current {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .width.current {
    border-color: var(--accent);
    background-color: var(--accent-soft);
  }
</style>

<script lang="ts">
  import type { Component } from "svelte";
  // The arrange toolbar, shown under the style bar for any selection:
  // align (to the selection, or to the slide for one element),
  // distribute, mirror, drawing order, and for shapes the outline's
  // color and width.
  import AlignStartVertical from "@lucide/svelte/icons/align-start-vertical";
  import AlignCenterVertical from "@lucide/svelte/icons/align-center-vertical";
  import AlignEndVertical from "@lucide/svelte/icons/align-end-vertical";
  import AlignStartHorizontal from "@lucide/svelte/icons/align-start-horizontal";
  import AlignCenterHorizontal from "@lucide/svelte/icons/align-center-horizontal";
  import AlignEndHorizontal from "@lucide/svelte/icons/align-end-horizontal";
  import AlignHorizontalDistributeCenter from "@lucide/svelte/icons/align-horizontal-distribute-center";
  import AlignVerticalDistributeCenter from "@lucide/svelte/icons/align-vertical-distribute-center";
  import FlipHorizontal2 from "@lucide/svelte/icons/flip-horizontal-2";
  import FlipVertical2 from "@lucide/svelte/icons/flip-vertical-2";
  import BringToFront from "@lucide/svelte/icons/bring-to-front";
  import SendToBack from "@lucide/svelte/icons/send-to-back";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import Ban from "@lucide/svelte/icons/ban";
  import { api, type ElementInfo } from "./api";

  let { elements, onrun, onmoved }: {
    /** The selected elements, the primary one first. */
    elements: ElementInfo[];
    onrun: (label: string, f: () => Promise<unknown>) => void;
    /** Called with the selection's indices after a reordering. */
    onmoved: (indices: number[]) => void;
  } = $props();

  const indices = $derived(elements.map((e) => e.index));
  const one = $derived(elements.length === 1 ? elements[0] : null);
  const stroked = $derived(elements.filter((e) => e.kind === "shape" || e.kind === "text" || e.kind === "table"));

  function arrange(op: string, label: string) {
    onrun(label, async () => { onmoved(await api.arrange(indices, op)); });
  }
  function stroke(change: { stroke?: string; stroke_width?: number }, label: string) {
    onrun(label, async () => { for (const e of stroked) await api.styleElement(e.index, change); });
  }
  const ALIGN: [string, string, Component][] = [
    ["align_left", "Align left", AlignStartVertical],
    ["align_center", "Align centers horizontally", AlignCenterVertical],
    ["align_right", "Align right", AlignEndVertical],
    ["align_top", "Align top", AlignStartHorizontal],
    ["align_middle", "Align centers vertically", AlignCenterHorizontal],
    ["align_bottom", "Align bottom", AlignEndHorizontal],
  ];
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="arrangebar" onpointerdown={(e) => e.stopPropagation()}>
  <span class="scope" title="Alignment is to the other selected elements, or to the slide for one element">Arrange · {elements.length > 1 ? `${elements.length} items` : "on the slide"}</span>
  {#each ALIGN as [op, title, AlignIcon]}
    <button {title} aria-label={title} onclick={() => arrange(op, title)}><AlignIcon /></button>
  {/each}
  <span class="sep"></span>
  <button title="Distribute horizontally: equal gaps (3 or more)" aria-label="Distribute horizontally" disabled={elements.length < 3} onclick={() => arrange("distribute_h", "Distributed")}>
    <AlignHorizontalDistributeCenter /></button>
  <button title="Distribute vertically: equal gaps (3 or more)" aria-label="Distribute vertically" disabled={elements.length < 3} onclick={() => arrange("distribute_v", "Distributed")}>
    <AlignVerticalDistributeCenter /></button>
  <span class="sep"></span>
  <button title="Mirror left to right" aria-label="Mirror horizontally" onclick={() => arrange("mirror_h", "Mirrored")}>
    <FlipHorizontal2 /></button>
  <button title="Mirror top to bottom" aria-label="Mirror vertically" onclick={() => arrange("mirror_v", "Mirrored")}>
    <FlipVertical2 /></button>
  <span class="sep"></span>
  <button title="Bring to front" aria-label="Bring to front" onclick={() => arrange("front", "To front")}><BringToFront /></button>
  <button title="Bring forward" aria-label="Bring forward" onclick={() => arrange("forward", "Forward")}><ArrowUp /></button>
  <button title="Send backward" aria-label="Send backward" onclick={() => arrange("backward", "Backward")}><ArrowDown /></button>
  <button title="Send to back" aria-label="Send to back" onclick={() => arrange("back", "To back")}><SendToBack /></button>
  {#if stroked.length}
    <span class="sep"></span>
    <label title="Stroke color">stroke
      <input type="color" value={one?.stroke?.color ?? stroked[0].stroke?.color ?? "#000000"} onchange={(e) => stroke({ stroke: e.currentTarget.value }, "Stroke color")} />
    </label>
    <input type="number" title="Stroke width in points" min="0.25" max="40" step="0.25" value={one?.stroke?.width ?? stroked[0].stroke?.width ?? ""} placeholder="pt"
           onchange={(e) => stroke({ stroke_width: +e.currentTarget.value }, "Stroke width")} />
    <button title="No stroke" aria-label="No stroke" onclick={() => stroke({ stroke: "" }, "Stroke removed")}><Ban /></button>
  {/if}
</div>

<style>
  .arrangebar { display: flex; flex-wrap: nowrap; flex: none; align-items: center; gap: 4px; padding: 4px 8px; font-size: 12px; color: var(--muted); white-space: nowrap; border-left: 1px solid var(--border); }
  .scope { min-width: 0; }
  button { padding: 0; width: 28px; height: 26px; display: inline-flex; align-items: center; justify-content: center; }
  .sep { width: 1px; height: 18px; background: var(--border); margin: 0 4px; }
  input[type="color"] { width: 28px; height: 22px; padding: 0; border: 1px solid var(--border); background: none; }
  input[type="number"] { width: 56px; padding: 2px 4px; }
  label { display: inline-flex; align-items: center; gap: 4px; }
</style>

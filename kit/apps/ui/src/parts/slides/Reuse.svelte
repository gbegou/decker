<!--
  What the window of slides shows while something is taken from another presentation: that it
  is being read, its slides to choose from, then what did not come along.
-->
<script lang="ts">
  import type { Reuse } from "../../slides/reuse.svelte";
  import { nameOf } from "../../settings/settings";
  import { layoutName } from "../../slides/model";
  import { say } from "../../words/words";
  import SlidePicker from "./SlidePicker.svelte";

  interface Props {
    reuse: Reuse;
    /** Called when the box closes, to give the canvas the keyboard back. */
    onclose: () => void;
  }
  let { reuse, onclose }: Props = $props();
</script>

{#if reuse.reading}
  <div class="toast" role="status">{say("reuse.reading", { name: nameOf(reuse.reading) })}</div>
{/if}
{#if reuse.picker}
  <SlidePicker
    overview={reuse.picker.overview}
    name={nameOf(reuse.picker.path)}
    onbring={(slides, formatting) => {
      void reuse.bring(slides, formatting);
      onclose();
    }}
    onclose={() => {
      reuse.picker = null;
      onclose();
    }}
  />
{/if}
{#if reuse.carried}
  <div class="toast" role="status" data-reuse-carried>
    <div>
      {#if reuse.carried.missing.length > 0}<p>{say("reuse.missing", { names: reuse.carried.missing.join(", ") })}</p>{/if}
      {#if reuse.carried.notations.length > 0}<p>{say("reuse.notations", { names: reuse.carried.notations.join(", ") })}</p>{/if}
      {#if reuse.carried.definitions.length > 0}<p>{say("reuse.definitions", { names: reuse.carried.definitions.join(", ") })}</p>{/if}
      {#if reuse.carried.kept > 0}<p>{say("reuse.kept", { count: reuse.carried.kept, names: reuse.carried.layouts.map(layoutName).join(", ") })}</p>{/if}
    </div>
    <button type="button" onclick={() => (reuse.carried = null)}>{say("news.close")}</button>
  </div>
{/if}

<style>
  .toast {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  p {
    margin: 2px 0;
  }
</style>

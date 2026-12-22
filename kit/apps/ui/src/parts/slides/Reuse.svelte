<!--
  What the window of slides shows while something is taken from another presentation: that it
  is being read, its slides to choose from, then what did not come along.
-->
<script lang="ts">
  import type { Reuse } from "../../slides/reuse.svelte";
  import { nameOf } from "../../settings/settings";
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
    onbring={(slides, look) => {
      void reuse.bring(slides, look);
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
      {#if reuse.carried.missing.length > 0}<p>{say("reuse.missing")} {reuse.carried.missing.join(", ")}</p>{/if}
      {#if reuse.carried.notations.length > 0}<p>{say("reuse.notations")} {reuse.carried.notations.join(", ")}</p>{/if}
      {#if reuse.carried.definitions.length > 0}<p>{say("reuse.definitions")} {reuse.carried.definitions.join(", ")}</p>{/if}
    </div>
    <button type="button" onclick={() => (reuse.carried = null)}>OK</button>
  </div>
{/if}

<style>
  .toast {
    position: fixed;
    left: 50%;
    bottom: 40px;
    z-index: 15;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: min(640px, 90vw);
    padding: 10px 14px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--panel);
    box-shadow: 0 6px 20px var(--hover);
  }
  p {
    margin: 2px 0;
  }
  button {
    padding: 3px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    cursor: pointer;
  }
</style>

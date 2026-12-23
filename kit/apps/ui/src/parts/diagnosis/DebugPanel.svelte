<!--
  The panel of the debug mode (F8): what has the keyboard, where the caret is, the last keys
  and what came of them, the last calls and their times, how fast the window draws. It takes
  neither the mouse nor the keyboard, so it can stay while the problem is made to happen.
-->
<script lang="ts">
  import { calls } from "../../diagnosis/calls";
  import type { Diagnosis } from "../../diagnosis/diagnosis.svelte";
  import { elementText, seen } from "../../diagnosis/input";
  import { say } from "../../words/words";

  interface Props {
    diagnosis: Diagnosis;
  }
  let { diagnosis }: Props = $props();

  /** What the panel shows, looked at four times a second: none of it says when it changes. */
  function look() {
    return {
      keyboard: `${document.hasFocus() ? "" : "NOT in this window; "}${elementText(document.activeElement)}`,
      keys: [...seen.last].reverse(),
      counts: `${seen.keys} keys, ${seen.unhandled} nobody handled`,
      calls: calls.last.map((made) => ({ ...made })).reverse(),
      edits: `${calls.edits}`,
      open: diagnosis.documentLines(),
    };
  }
  let shown = $state.raw(look());
  /** Frames drawn in the last second, and the longest wait between two. */
  let frames = $state("");

  $effect(() => {
    const timer = setInterval(() => (shown = look()), 250);
    let [count, longest, since, last] = [0, 0, performance.now(), performance.now()];
    let asked = requestAnimationFrame(function drawn(now) {
      count += 1;
      longest = Math.max(longest, now - last);
      last = now;
      if (now - since >= 1000) {
        frames = `${Math.round((count * 1000) / (now - since))} frames a second, longest wait ${Math.round(longest)} ms`;
        [count, longest, since] = [0, 0, now];
      }
      asked = requestAnimationFrame(drawn);
    });
    return () => {
      clearInterval(timer);
      cancelAnimationFrame(asked);
    };
  });
</script>

<div class="panel" data-debug-panel aria-hidden="true">
  <strong>{say("diagnosis.panel")}</strong>
  <p>{say("diagnosis.keyboard", { on: shown.keyboard })}</p>
  {#each shown.open as line}<p>{line}</p>{/each}
  <p>{frames}</p>
  <p>{say("diagnosis.edits", { time: shown.edits })}</p>
  <h4>{say("diagnosis.lastKeys")} ({shown.counts})</h4>
  {#each shown.keys as key}<p>{key}</p>{/each}
  <h4>{say("diagnosis.lastCalls")}</h4>
  {#each shown.calls as made}
    <p class:failed={made.failed}>{made.name}: {made.took === null ? "…" : `${made.took.toFixed(1)} ms`}{made.failed ? " refused" : ""}</p>
  {/each}
</div>

<style>
  .panel {
    position: fixed;
    left: 12px;
    bottom: 34px;
    z-index: 29;
    width: 380px;
    max-height: 70vh;
    overflow: hidden;
    padding: 8px 12px;
    box-sizing: border-box;
    border-radius: var(--radius);
    background: rgba(20, 22, 30, 0.88);
    color: #e6e8ee;
    font: 11px/1.45 ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    /* The mouse goes through to what is under. */
    pointer-events: none;
  }
  p,
  h4 {
    margin: 0;
    overflow-wrap: anywhere;
  }
  h4 {
    margin-top: 6px;
    color: #a0a6b5;
    font-weight: normal;
  }
  .failed {
    color: #ff9a90;
  }
</style>

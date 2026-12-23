<!--
  What a window shows, over whatever is in it, when something goes wrong or is being looked
  for: the box of the diagnostics, the notice after a run that did not end properly, the panel
  and the mark of the debug mode. Mounted once in every window by its `main.ts`, beside the app
  and not inside it: it still works when the app does not.

  An audience must never see it: while `diagnosis.hidden` is set, only what the person just asked
  for shows (the box, the answer to a command).
-->
<script lang="ts">
  import type { Diagnosis } from "../../diagnosis/diagnosis.svelte";
  import { say } from "../../words/words";
  import DebugMark from "./DebugMark.svelte";
  import DebugPanel from "./DebugPanel.svelte";
  import DiagnosisBox from "./DiagnosisBox.svelte";

  interface Props {
    diagnosis: Diagnosis;
    /** Whether this window tells that the last run did not end properly: the first one does. */
    first?: boolean;
  }
  let { diagnosis, first = false }: Props = $props();

  const unfinished = $derived(first && !diagnosis.hidden ? diagnosis.state.unfinished : null);

  /** F8 shows or hides the panel of the debug mode, before anything else hears the key. */
  function keyDown(event: KeyboardEvent): void {
    if (event.key !== "F8" || event.ctrlKey || event.metaKey || event.altKey) return;
    // In front of an audience, a key pressed by mistake shows nothing.
    if (diagnosis.hidden && !diagnosis.state.debug) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (diagnosis.state.debug) diagnosis.overlay = !diagnosis.overlay;
    else diagnosis.notice = { text: say("diagnosis.needsDebug"), failed: false };
  }

  // What was told goes by itself; a refusal stays until it is closed.
  $effect(() => {
    const notice = diagnosis.notice;
    if (!notice || notice.failed) return;
    const timer = setTimeout(() => (diagnosis.notice = null), 12_000);
    return () => clearTimeout(timer);
  });
</script>

<svelte:window onkeydowncapture={keyDown} />

<div class="corner">
  {#if unfinished}
    <div class="toast" role="alert" data-diagnosis="unfinished">
      <p>{say("diagnosis.unfinished")}</p>
      {#if unfinished.report}<p class="path">{say("diagnosis.report", { path: unfinished.report })}</p>{/if}
      <div class="row">
        <button type="button" disabled={diagnosis.busy} onclick={() => void diagnosis.copy()}>{say("copyDiagnostics")}</button>
        <button type="button" disabled={diagnosis.busy} onclick={() => void diagnosis.save()}>{say("saveDiagnostics")}</button>
        <button type="button" onclick={() => void diagnosis.acknowledge()}>{say("diagnosis.close")}</button>
      </div>
    </div>
  {/if}
  {#if diagnosis.notice}
    <div class="toast" role={diagnosis.notice.failed ? "alert" : "status"} data-diagnosis="notice">
      <p class="path">{diagnosis.notice.text}</p>
      <div class="row"><button type="button" onclick={() => (diagnosis.notice = null)}>{say("diagnosis.close")}</button></div>
    </div>
  {/if}
  {#if !diagnosis.hidden && diagnosis.bars === 0 && (diagnosis.state.debug || diagnosis.state.recording)}
    <div class="mark"><DebugMark {diagnosis} /></div>
  {/if}
</div>
{#if diagnosis.overlay && !diagnosis.hidden}<DebugPanel {diagnosis} />{/if}
{#if diagnosis.box}<DiagnosisBox {diagnosis} box={diagnosis.box} />{/if}

<style>
  /* Above the status bar, on the side where nothing is typed. */
  .corner {
    position: fixed;
    right: 12px;
    bottom: 34px;
    z-index: 30;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    max-width: min(520px, calc(100vw - 24px));
  }
  .toast,
  .mark {
    position: static;
    transform: none;
    width: auto;
    max-width: 100%;
  }
  .mark {
    box-sizing: border-box;
    padding: 3px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow-menu);
  }
  p {
    margin: 0 0 8px;
  }
  /* A path has no space to break at. */
  .path {
    overflow-wrap: anywhere;
    user-select: text;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }
</style>

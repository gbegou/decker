<!--
  What is asked when a macro is run and this computer has no Python for it: get decker's own, choose
  one, or cancel. Where there are Pythons, the list asks (PythonPicker.svelte).
-->
<script lang="ts">
  import type { Pythons } from "../../macros/pythons.svelte";
  import { say, told } from "../../words/words";
  import { dialog } from "../dialog";

  interface Props {
    pythons: Pythons;
  }
  let { pythons }: Props = $props();

  const busy = $derived(pythons.trying || pythons.progress !== null);
</script>

<div class="veil" role="presentation">
  <div class="dialog box" role="dialog" tabindex="-1" aria-label={say("python.needed")} aria-busy={busy} use:dialog={() => pythons.close()}>
    <h2>{say("python.needed")}</h2>
    <p>{say("python.none")} {#if pythons.getting}{say("python.about")}{/if}</p>
    {#if pythons.problem}<p class="problem" role="alert">{told(pythons.problem)}</p>{/if}
    {#if pythons.progress !== null}
      <p role="status">{say("python.getting", { percent: Math.floor(pythons.progress * 100) })}</p>
      <progress value={pythons.progress} aria-label={say("python.needed")}></progress>
    {/if}
    <div class="actions">
      <button type="button" onclick={() => (pythons.progress === null ? pythons.close() : void pythons.giveUp())}>{say("macros.cancel")}</button>
      <button type="button" data-answer="choose" disabled={busy} onclick={() => (pythons.choosing = true)}>{say("python.choose")}</button>
      {#if pythons.getting}<button type="button" class="main" data-answer="get" disabled={busy} onclick={() => void pythons.get(false)}>{pythons.getting}</button>{/if}
    </div>
  </div>
</div>

<style>
  .box {
    width: 620px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px;
  }
  p {
    margin: 0;
  }
  progress {
    width: 100%;
  }
  .problem {
    color: var(--error);
    overflow-wrap: anywhere;
  }
</style>

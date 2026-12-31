<!--
  The line over the pages that says, before any macro fails, that macros need a Python and this computer has none:
  get decker's own, choose another, or not now. It takes nothing over; typing goes on.

  When it shows is said in pythons.svelte.ts.
-->
<script lang="ts">
  import type { Pythons } from "../../macros/pythons.svelte";
  import { say, told } from "../../words/words";

  interface Props {
    pythons: Pythons;
  }
  let { pythons }: Props = $props();
</script>

<div class="question" role="status" data-python-notice>
  {say("python.needed")}
  {#if pythons.problem}<span class="problem">{told(pythons.problem)}</span>{/if}
  {#if pythons.getting}<button type="button" data-answer="get" onclick={() => void pythons.getFromNotice()}>{pythons.getting}</button>{/if}
  <button type="button" data-answer="choose" onclick={() => pythons.show()}>{say("python.choose")}</button>
  <button type="button" data-answer="later" onclick={() => pythons.notNow()}>{say("python.later")}</button>
</div>

<style>
  .problem {
    color: var(--error);
    overflow-wrap: anywhere;
  }
</style>

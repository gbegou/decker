<!-- Something that was done, said in a line over the pages until the person closes it, with what there is to read about it. -->
<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import { say, told } from "../words/words";

  interface Props {
    /** What was done. */
    text: string;
    /** What there is to read: what could not be exported as it is, say. */
    problems?: string[];
    /** The name of that list, for a screen reader. */
    label?: string;
    /** Opens the file it is about; left out when there is none, or nothing opens it. */
    onopen?: () => void;
    /** Shows that file in its folder. */
    onshow?: () => void;
    /** Closes the line. */
    onclose: () => void;
  }
  let { text, problems = [], label, onopen, onshow, onclose }: Props = $props();
</script>

<div class="question" role="status" data-told>
  {text}
  {#if onopen}<button type="button" onclick={onopen}>{say("export.open")}</button>{/if}
  {#if onshow}<button type="button" onclick={onshow}>{say("export.show")}</button>{/if}
  <button type="button" class="quiet icon" aria-label={say("news.close")} data-tip={say("news.close")} onclick={onclose}><Icon name="close" /></button>
  {#if problems.length > 0}
    <ul aria-label={label}>
      {#each problems as problem}<li>{told(problem)}</li>{/each}
    </ul>
  {/if}
</div>

<style>
  /* At the end of the line, where the other bars have it. */
  .icon {
    margin-left: auto;
  }
</style>

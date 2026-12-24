<!-- Something that was done, said in a line over the pages until the person closes it, with what there is to read about it. -->
<script lang="ts">
  import { say } from "../words/words";

  interface Props {
    /** What was done. */
    text: string;
    /** What there is to read: what could not be exported as it is, say. */
    remarks?: string[];
    /** The name of that list, for a screen reader. */
    label?: string;
    /** Closes the line. */
    onclose: () => void;
  }
  let { text, remarks = [], label, onclose }: Props = $props();
</script>

<div class="question" role="status">
  {text}
  <button type="button" onclick={onclose}>{say("news.close")}</button>
  {#if remarks.length > 0}
    <ul aria-label={label}>
      {#each remarks as remark}<li>{remark}</li>{/each}
    </ul>
  {/if}
</div>

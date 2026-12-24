<!--
  What is asked when something to copy from a library file is in the document with other
  content: which keys or names clash, and the two ways out, keep the document's or take the
  library file's. Shared by the bibliography and the notation panels.
-->
<script lang="ts">
  import { say } from "../../words/words";

  interface Props {
    /** The sentence that names what clashed. */
    message: string;
    onkeep: () => void;
    ontake: () => void;
  }
  let { message, onkeep, ontake }: Props = $props();
</script>

<div class="sure" role="alert">
  <p>{message}</p>
  <button type="button" onclick={onkeep}>{say("library.keepMine")}</button>
  <button type="button" onclick={ontake}>{say("library.takeTheirs")}</button>
</div>

<style>
  .sure {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
  .sure p {
    flex-basis: 100%;
  }
</style>

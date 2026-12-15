<!--
  What is asked when something to copy from a master file is in the document with other
  content: which keys or names clash, and the two ways out, keep the document's or take the
  master file's. Shared by the bibliography and the notation panels.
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

<div class="clash" role="alert">
  <p>{message}</p>
  <button type="button" onclick={onkeep}>{say("library.keepMine")}</button>
  <button type="button" onclick={ontake}>{say("library.takeTheirs")}</button>
</div>

<style>
  .clash {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px;
    border: 1px solid var(--warning);
    border-radius: var(--radius);
  }
  .clash p {
    flex-basis: 100%;
    margin: 0;
  }
</style>

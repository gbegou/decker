<!--
  The question asked before a form with something typed in it gives its place to another
  one: go on with it, or drop what was typed. Nothing typed is lost without a yes.
-->
<script lang="ts">
  import { say } from "../../words/words";

  interface Props {
    /** What the form is about: the key of an entry, the name of a notation; empty for a new one. */
    name: string;
    /** Goes back to the form. */
    onstay: () => void;
    /** Drops what was typed and goes on. */
    ondrop: () => void;
  }
  let { name, onstay, ondrop }: Props = $props();

  let stay: HTMLButtonElement | undefined = $state();
  // The question takes the keyboard: Enter goes on with the form, which loses nothing.
  $effect(() => stay?.focus());
</script>

<div class="unsaved" role="alert">
  <p>{name === "" ? say("form.unsavedNew") : say("form.unsaved", { name })}</p>
  <button type="button" bind:this={stay} onclick={onstay}>{say("form.stay")}</button>
  <button type="button" onclick={ondrop}>{say("form.drop")}</button>
</div>

<style>
  .unsaved {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px;
    margin-bottom: 6px;
    border: 1px solid var(--warning);
    border-radius: var(--radius);
  }
  p {
    flex-basis: 100%;
    margin: 0;
  }
</style>

<!--
  The variables of the texts of layouts and themes (`{{slide}}`, `{{section}}`…), listed
  while a layout or a theme is edited: a click puts a box saying that variable on it,
  filled in on every slide that uses it. A box that holds more than a variable (`Slide
  {{slide}} of {{slides}}`) is then typed in the source.
-->
<script lang="ts">
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { lineBox, VARIABLES, written } from "../../slides/starters";
  import { say } from "../../words/words";

  interface Props {
    /** Runs a command on the layout or theme shown. */
    run: (command: SlideCommand) => void;
  }
  let { run }: Props = $props();
</script>

<fieldset data-variables>
  <legend>{say("variables.title")}</legend>
  <p>{say("variables.hint")}</p>
  <div class="list">
    {#each VARIABLES as variable}
      <button
        type="button"
        data-variable={variable}
        data-tip={say("variables.insert", { name: written(variable) })}
        onclick={() =>
          run({ type: "InsertElement", value: { what: { type: "Kind", value: lineBox(written(variable)) }, rect: null } })}
      >
        {written(variable)}
      </button>
    {/each}
  </div>
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  p {
    color: var(--ink-soft);
  }
  .list {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  button {
    padding: 2px 6px;
    font-family: var(--mono);
    font-size: var(--text-small);
  }
</style>
